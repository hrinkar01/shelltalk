// use argon2::password_hash::phc::Ident;

use crate::error::VaultError;
use crate::identity::Identity;

const VAULT_VERSION: u8 = 1;
const KDF_ARGON2ID: u8 = 1;
const DEFAULT_M_COST_KIB: u32 = 65_536;
const DEFAULT_T_COST: u32 = 3;
const DEFAULT_P_COST: u32 = 1;
const MAX_VAULT_BYTES: u64 = 4096;

pub fn validate_passphrase(passphrase: &str) -> Result<(), VaultError> {
    if passphrase.is_empty() {
        return Err(VaultError::InvalidPassphrase("Password cannot be empty"));
    }
    if passphrase.chars().count() >= 12 || passphrase.split_whitespace().count() >= 4 {
        Ok(())
    } else {
        Err(VaultError::InvalidPassphrase(
            "use at least 12 characters or 4 words",
        ))
    }
}

pub fn derive_key(
    passphrase: &str,
    salt: &[u8; 16],
    m_kib: u32,
    t: u32,
    p: u32,
) -> Result<zeroize::Zeroizing<[u8; 32]>, VaultError> {
    let params =
        argon2::Params::new(m_kib, t, p, Some(32)).map_err(|_| VaultError::UnlockFailed)?;

    // Build the Argon2id hasher using the standard v0x13 (v1.3) algorithm.
    let argon2 = argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);

    let mut key = zeroize::Zeroizing::new([0u8; 32]);

    argon2
        .hash_password_into(passphrase.as_bytes(), salt, &mut *key)
        .map_err(|_| VaultError::UnlockFailed)?;

    Ok(key)
}

pub fn create_vault(
    path: &std::path::Path,
    passphrase: &str,
    identity: &Identity,
) -> Result<(), VaultError> {
    validate_passphrase(passphrase)?;
    let salt: [u8; 16] = rand::random();
    let nonce: [u8; 12] = rand::random();
    let key = derive_key(
        passphrase,
        &salt,
        DEFAULT_M_COST_KIB,
        DEFAULT_T_COST,
        DEFAULT_P_COST,
    )?;

    // === BLOCK 1: Build the 42-byte cleartext header ===
    // This metadata stays unencrypted so unlock_vault knows how to derive the key later.
    let mut header = Vec::with_capacity(42);
    header.push(VAULT_VERSION); // 1 byte: format version (1)
    header.push(KDF_ARGON2ID); // 1 byte: KDF type (1 = Argon2id)
    header.extend_from_slice(&DEFAULT_M_COST_KIB.to_le_bytes()); // 4 bytes: RAM cost (65536 KiB)
    header.extend_from_slice(&DEFAULT_T_COST.to_le_bytes()); // 4 bytes: iterations (3)
    header.extend_from_slice(&DEFAULT_P_COST.to_le_bytes()); // 4 bytes: lanes/threads (1)
    header.extend_from_slice(&salt); // 16 bytes: random salt
    header.extend_from_slice(&nonce); // 12 bytes: random nonce

    // === BLOCK 2: Encrypt the Ed25519 private key ===
    use chacha20poly1305::{
        ChaCha20Poly1305,
        aead::{Aead, KeyInit, Payload},
    };
    // Create the cipher using our 32-byte Argon2id key.
    let cipher = ChaCha20Poly1305::new((&*key).into());
    // Get the 32-byte private key wrapped in Zeroizing (auto-wiped when dropped).
    let secret = identity.to_bytes();
    // Encrypt `secret` and tamper-protect `header` (aad = Associated Authenticated Data).
    let ciphertext = cipher
        .encrypt(
            (&nonce).into(),
            Payload {
                msg: &*secret,
                aad: &header,
            },
        )
        .map_err(|_| VaultError::UnlockFailed)?;

    // === BLOCK 3: Atomic write to disk ===
    // Write to a temporary file first so a crash never corrupts vault.v1.
    let tmp_path = path.with_extension("tmp");
    let write_res = (|| -> std::io::Result<()> {
        use std::io::Write;
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);

        // On macOS/Linux, lock the file to owner-only (rw-------).
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }

        let mut file = opts.open(&tmp_path)?;
        file.write_all(&header)?;
        file.write_all(&ciphertext)?;
        file.sync_all()?; // Flush to disk before renaming.
        std::fs::rename(&tmp_path, path)?;
        Ok(())
    })();

    // If anything failed, delete the temp file and return the error.
    if let Err(err) = write_res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(VaultError::Io(err));
    }

    Ok(())
}

pub fn unlock_vault(path: &std::path::Path, passphrase: &str) -> Result<Identity, VaultError> {
    if std::fs::metadata(path)?.len() > MAX_VAULT_BYTES {
        return Err(VaultError::UnlockFailed);
    }
    let data = std::fs::read(path)?;
    if data.len() < 42 + 16 {
        return Err(VaultError::UnlockFailed);
    }
    // Split into the 42-byte cleartext header and the encrypted payload.
    let (header, ciphertext) = data.split_at(42);
    if header[0] != VAULT_VERSION || header[1] != KDF_ARGON2ID {
        return Err(VaultError::UnlockFailed);
    }

    // Read Argon2id parameters from the header and reject out-of-bounds values.
    let m_kib = u32::from_le_bytes(
        header[2..6]
            .try_into()
            .map_err(|_| VaultError::UnlockFailed)?,
    );
    let t = u32::from_le_bytes(
        header[6..10]
            .try_into()
            .map_err(|_| VaultError::UnlockFailed)?,
    );
    let p = u32::from_le_bytes(
        header[10..14]
            .try_into()
            .map_err(|_| VaultError::UnlockFailed)?,
    );
    if !(8_192..=262_144).contains(&m_kib) || !(1..=10).contains(&t) || !(1..=4).contains(&p) {
        return Err(VaultError::UnlockFailed);
    }

    let salt: [u8; 16] = header[14..30]
        .try_into()
        .map_err(|_| VaultError::UnlockFailed)?;
    let nonce: [u8; 12] = header[30..42]
        .try_into()
        .map_err(|_| VaultError::UnlockFailed)?;

    // Derive the key and decrypt (header is checked as AAD for tampering).
    let key = derive_key(passphrase, &salt, m_kib, t, p)?;
    use chacha20poly1305::{
        ChaCha20Poly1305,
        aead::{Aead, KeyInit, Payload},
    };
    let cipher = ChaCha20Poly1305::new((&*key).into());
    let plaintext = zeroize::Zeroizing::new(
        cipher
            .decrypt(
                (&nonce).into(),
                Payload {
                    msg: ciphertext,
                    aad: header,
                },
            )
            .map_err(|_| VaultError::UnlockFailed)?,
    );

    let secret: [u8; 32] = plaintext
        .as_slice()
        .try_into()
        .map_err(|_| VaultError::UnlockFailed)?;
    Ok(Identity::from_bytes(&secret))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_passphrase_test() {
        let mut passphrase = "test password to check validate_passphrase";
        let result01_of_validpassphrase = validate_passphrase(passphrase);
        assert!(result01_of_validpassphrase.is_ok());
    }

    #[test]
    fn derive_key_test() {
        let passphrase = "test password to check derive_key";
        let salt = [1u8; 16];
        let m_kib = DEFAULT_M_COST_KIB;
        let t = DEFAULT_T_COST;
        let p = DEFAULT_P_COST;
        let result_of_derive_key = derive_key(passphrase, &salt, m_kib, t, p);

        assert!(result_of_derive_key.is_ok());
    }
}

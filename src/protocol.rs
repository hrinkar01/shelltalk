pub const PROTOCOL_VERSION: u8 = 1;
pub const MAX_ENVELOPE_BYTES: usize = 40 * 1024;
pub const MAX_RECEIPT_BYTES: usize = 1024;
pub const MAX_INVITE_BYTES: usize = 2048;
pub const MAX_PRESENCE_BYTES: usize = 256;
pub const MAX_PLAINTEXT_BYTES: usize = 32 * 1024;

#[derive(thiserror::Error, serde::Serialize, serde::Deserialize, Debug, Clone, Eq, PartialEq)]
pub enum ProtocolError {
    #[error("unsupported protocol version: {0}")]
    UnsupportedVersion(u8),
    #[error("frame too large: {actual} > {max}")]
    Oversized { actual: usize, max: usize },
    #[error("malformed frame")]
    Malformed,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Envelope {
    pub msg_id: [u8; 16],
    pub seq: u64,
    pub sent_at_ms: i64,
    pub ciphertext: Vec<u8>,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    pub msg_id: [u8; 16],
    pub delivered_at_ms: i64,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct InviteCard {
    pub identity_pk: [u8; 32],
    pub transport_id: String,
    pub signature: Vec<u8>,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct PresenceFrame {
    pub timestamp_ms: i64,
}

pub fn encode_frame<T: serde::Serialize>(
    value: &T,
    max_bytes: usize,
) -> Result<Vec<u8>, ProtocolError> {
    let mut out = vec![PROTOCOL_VERSION];
    let payload = postcard::to_allocvec(value).map_err(|_| ProtocolError::Malformed)?;
    out.extend_from_slice(&payload);
    if out.len() > max_bytes {
        return Err(ProtocolError::Oversized {
            actual: out.len(),
            max: max_bytes,
        });
    }
    Ok(out)
}

pub fn decode_frame<T: serde::de::DeserializeOwned>(
    bytes: &[u8],
    max_bytes: usize,
) -> Result<T, ProtocolError> {
    if bytes.is_empty() {
        return Err(ProtocolError::Malformed);
    }
    if bytes.len() > max_bytes {
        return Err(ProtocolError::Oversized {
            actual: bytes.len(),
            max: max_bytes,
        });
    }
    if bytes[0] != PROTOCOL_VERSION {
        return Err(ProtocolError::UnsupportedVersion(bytes[0]));
    }
    let (val, rest) =
        postcard::take_from_bytes::<T>(&bytes[1..]).map_err(|_| ProtocolError::Malformed)?;
    if !rest.is_empty() {
        return Err(ProtocolError::Malformed);
    }
    Ok(val)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encode_frame() {
        let value = Receipt {
            msg_id: [1u8; 16],
            delivered_at_ms: 12_345,
        };
        let result = encode_frame(&value, MAX_RECEIPT_BYTES);
        assert!(result.is_ok());

        let value = Receipt {
            msg_id: [1u8; 16],
            delivered_at_ms: 12_345,
        };
        let result = encode_frame(&value, 2);
        assert!(matches!(result, Err(ProtocolError::Oversized { .. })));
    }

    #[test]
    fn test_decode_frame() {
        let bytes = vec![99, 1, 2, 3];
        let result = decode_frame::<Receipt>(&bytes, MAX_RECEIPT_BYTES);
        assert_eq!(result, Err(ProtocolError::UnsupportedVersion(bytes[0])));
    }

    #[test]
    fn round_trip_of_encode_frame_and_decode_frame() {
        let value = Receipt {
            msg_id: [1u8; 16],
            delivered_at_ms: 12_345,
        };
        let encoded_result = encode_frame(&value, MAX_RECEIPT_BYTES).unwrap();
        let decoded_result: Receipt = decode_frame(&encoded_result, MAX_RECEIPT_BYTES).unwrap();

        assert_eq!(decoded_result, value);
    }

    #[test]
    fn round_trip_of_all_frames() {
        let env = Envelope {
            msg_id: [1u8; 16],
            seq: 1,
            sent_at_ms: 100,
            ciphertext: vec![1, 2, 3, 4],
        };
        let card = InviteCard {
            identity_pk: [2u8; 32],
            transport_id: "Node1".into(),
            signature: vec![9, 8, 7],
        };
        let presence_frame = PresenceFrame { timestamp_ms: 555 };

        // `&env` borrows `env` so `encode_frame` can read it; `.unwrap()` extracts `Vec<u8>` from `Result` (or fails the test).
        let enc_env = encode_frame(&env, MAX_ENVELOPE_BYTES).unwrap();
        // `: Envelope` tells Rust what type `T` to decode; `&enc_env` borrows the encoded bytes as `&[u8]`.
        let dec_env: Envelope = decode_frame(&enc_env, MAX_ENVELOPE_BYTES).unwrap();
        // `assert_eq!` checks `dec_env == env` using `PartialEq` and panics if they differ.
        assert_eq!(dec_env, env);

        // Same encode -> decode -> assert round-trip for `InviteCard`.
        let enc_card = encode_frame(&card, MAX_INVITE_BYTES).unwrap();
        let dec_card: InviteCard = decode_frame(&enc_card, MAX_INVITE_BYTES).unwrap();
        assert_eq!(dec_card, card);

        // Same encode -> decode -> assert round-trip for `PresenceFrame`.
        let enc_pres = encode_frame(&presence_frame, MAX_PRESENCE_BYTES).unwrap();
        let dec_pres: PresenceFrame = decode_frame(&enc_pres, MAX_PRESENCE_BYTES).unwrap();
        assert_eq!(dec_pres, presence_frame);
    }

    #[test]
    fn decode_rejects_truncation_and_trailing_bytes() {
        let env = Envelope {
            msg_id: [1u8; 16],
            seq: 1,
            sent_at_ms: 100,
            ciphertext: vec![1, 2, 3, 4],
        };
        let encoded = encode_frame(&env, MAX_ENVELOPE_BYTES).unwrap();

        // Every prefix shorter than the full frame must fail cleanly.
        for len in 0..encoded.len() {
            assert!(decode_frame::<Envelope>(&encoded[..len], MAX_ENVELOPE_BYTES).is_err());
        }

        // Extra trailing byte must fail with Malformed.
        let mut with_trailing = encoded;
        with_trailing.push(0xAA);
        assert_eq!(
            decode_frame::<Envelope>(&with_trailing, MAX_ENVELOPE_BYTES),
            Err(ProtocolError::Malformed)
        );
    }
}

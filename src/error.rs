#[derive(thiserror::Error, Debug)]
pub enum VaultError {
    #[error("Password did not unlock this identity.")]
    UnlockFailed,

    #[error("Invalid password: {0}")]
    InvalidPassphrase(&'static str),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

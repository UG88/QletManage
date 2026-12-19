use thiserror::Error;

#[derive(Debug, Error)]
pub enum QletError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("Authentication required or invalid credentials: {0}")]
    Auth(String),

    #[error("Network or API error: {0}")]
    Network(String),

    #[error("Rate limited by remote service: {0}")]
    RateLimited(String),

    #[error("Git operation failed: {0}")]
    Git(String),

    #[error("Unsafe or invalid archive: {0}")]
    UnsafeArchive(String),

    #[error("Security policy blocked operation: {0}")]
    SecurityBlocked(String),

    #[error("Database error: {0}")]
    Database(String),

    #[error("Platform error: {0}")]
    Platform(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Operation cancelled")]
    Cancelled,
}

pub type Result<T> = std::result::Result<T, QletError>;

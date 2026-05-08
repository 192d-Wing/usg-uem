//! Device-side domain logic: enrollment, check-in assembly, status ingest.

pub mod assignments;
pub mod checkin;
pub mod enrollment;
pub mod inventory;
pub mod tokens;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum DeviceServiceError {
    #[error("invalid enrollment token")]
    InvalidEnrollmentToken,
    #[error("enrollment token expired")]
    TokenExpired,
    #[error("enrollment token exhausted")]
    TokenExhausted,
    #[error("token revoked")]
    TokenRevoked,
    #[error("device not found")]
    DeviceNotFound,
    #[error("clock skew too large")]
    ClockSkew,
    #[error("internal error: {0}")]
    Internal(String),
    #[error("database error: {0}")]
    Db(#[from] sqlx::Error),
}

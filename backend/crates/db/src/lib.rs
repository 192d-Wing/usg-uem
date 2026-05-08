//! Thin database layer: connection pool, migrations, error mapping, and a
//! handful of low-level helpers. Domain queries live in their own service
//! crates (`device-service`, `app-service`, ...).

use std::time::Duration;

use sqlx::{postgres::PgPoolOptions, PgPool};
use thiserror::Error;
use tracing::info;

pub use sqlx::Error as SqlxError;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("database connection failure: {0}")]
    Connect(#[source] sqlx::Error),
    #[error("migration failed: {0}")]
    Migrate(#[source] sqlx::migrate::MigrateError),
    #[error("not found")]
    NotFound,
    #[error("unique violation: {0}")]
    UniqueViolation(String),
    #[error("foreign-key violation: {0}")]
    ForeignKey(String),
    #[error(transparent)]
    Other(#[from] sqlx::Error),
}

#[derive(Debug, Clone)]
pub struct DbConfig {
    pub url: String,
    pub max_connections: u32,
    pub acquire_timeout: Duration,
}

pub async fn connect(cfg: &DbConfig) -> Result<PgPool, DbError> {
    info!(url = %scrub_url(&cfg.url), "connecting to postgres");
    let pool = PgPoolOptions::new()
        .max_connections(cfg.max_connections)
        .acquire_timeout(cfg.acquire_timeout)
        .connect(&cfg.url)
        .await
        .map_err(DbError::Connect)?;
    Ok(pool)
}

/// Run all migrations under `backend/migrations/`.
pub async fn run_migrations(pool: &PgPool) -> Result<(), DbError> {
    sqlx::migrate!("../../migrations")
        .run(pool)
        .await
        .map_err(DbError::Migrate)
}

/// Map a `sqlx::Error` from a unique/foreign-key constraint into a friendlier
/// `DbError` variant. Otherwise returns `Other`.
pub fn map_constraint_err(err: sqlx::Error) -> DbError {
    if let Some(db_err) = err.as_database_error() {
        let code = db_err.code().unwrap_or_default();
        // Postgres SQLSTATEs:
        //   23505 = unique_violation
        //   23503 = foreign_key_violation
        match code.as_ref() {
            "23505" => return DbError::UniqueViolation(db_err.message().to_string()),
            "23503" => return DbError::ForeignKey(db_err.message().to_string()),
            _ => {}
        }
    }
    DbError::Other(err)
}

fn scrub_url(s: &str) -> String {
    // Replace password between ':' and '@'. Best-effort, never panics.
    if let Some(at) = s.find('@') {
        if let Some(colon) = s[..at].rfind(':') {
            let mut out = String::with_capacity(s.len());
            out.push_str(&s[..=colon]);
            out.push_str("***");
            out.push_str(&s[at..]);
            return out;
        }
    }
    s.to_string()
}

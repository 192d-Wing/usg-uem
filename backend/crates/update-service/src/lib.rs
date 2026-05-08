//! Windows Update management.
//!
//! Two background concerns:
//!   * `metadata` — fetch update catalog from upstream (Microsoft Update / WSUS)
//!     and upsert into `update_catalog`. Stub: see `metadata::sync()`.
//!   * `assignment` — for each device, pull approvals from `update_approvals`
//!     joined with the device's `update_ring_id`, plus deferral math.
//!
//! Status ingestion lives in `device-service::checkin::ingest_status` for
//! co-location with deployment status.

pub mod metadata;
pub mod rings;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum UpdateServiceError {
    #[error("not found")]
    NotFound,
    #[error("db: {0}")]
    Db(#[from] sqlx::Error),
}

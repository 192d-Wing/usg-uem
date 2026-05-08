//! Update catalog metadata sync (stub).
//!
//! Production: poll Microsoft Update or a WSUS-style upstream, materialize
//! into `update_catalog`, follow supersedence chains. The CDN layer
//! optionally caches the binary content for delivery optimization.

use crate::UpdateServiceError;
use sqlx::PgPool;

/// Stub: in MVP we just upsert a small set of well-known updates so the UI
/// has something to show. Replace with a real fetcher.
pub async fn sync(_pool: &PgPool) -> Result<usize, UpdateServiceError> {
    // TODO(prod): fetch from Microsoft Update / WSUS upstream, upsert into update_catalog.
    Ok(0)
}

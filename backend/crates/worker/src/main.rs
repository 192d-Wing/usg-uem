//! Background worker process.
//!
//! Jobs (MVP):
//!   * partition maintainer — pre-creates next month's partitions for
//!     `audit_events` and `device_checkins`.
//!   * audit verifier — walks audit hash chains hourly per tenant.
//!   * update catalog sync — stub, runs `update_service::metadata::sync`.
//!
//! Production: drive these off Redis Streams or NATS JetStream and add a
//! supervised retry policy. The MVP just runs them on `tokio::time::interval`.

use std::time::Duration;

use anyhow::Result;
use sqlx::PgPool;
use tokio::time::{interval, MissedTickBehavior};
use tracing::{error, info};

#[tokio::main]
async fn main() -> Result<()> {
    let _ = dotenvy::dotenv();
    uem_telemetry::init_logging()?;
    let _ = uem_telemetry::init_metrics();

    let cfg = uem_db::DbConfig {
        url: std::env::var("DATABASE_URL").unwrap_or_else(|_| {
            "postgres://uem:uem@localhost:5432/uem".to_string()
        }),
        max_connections: 5,
        acquire_timeout: Duration::from_secs(10),
    };
    let pool = uem_db::connect(&cfg).await?;
    info!("worker started");

    tokio::join!(
        run_periodic("partition_maintainer", Duration::from_secs(3600), {
            let pool = pool.clone();
            move || partition_maintainer(pool.clone())
        }),
        run_periodic("audit_verifier", Duration::from_secs(3600), {
            let pool = pool.clone();
            move || audit_verifier(pool.clone())
        }),
        run_periodic("update_metadata_sync", Duration::from_secs(900), {
            let pool = pool.clone();
            move || {
                let pool = pool.clone();
                async move {
                    if let Err(e) = uem_update_service::metadata::sync(&pool).await {
                        error!(error=%e, "update metadata sync failed");
                    }
                    Ok(())
                }
            }
        }),
    );

    Ok(())
}

async fn run_periodic<F, Fut>(name: &'static str, period: Duration, mut f: F)
where
    F: FnMut() -> Fut + Send,
    Fut: std::future::Future<Output = Result<()>> + Send,
{
    let mut tick = interval(period);
    tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
    loop {
        tick.tick().await;
        let started = std::time::Instant::now();
        match f().await {
            Ok(_) => info!(job = name, dur_ms = started.elapsed().as_millis() as u64, "ok"),
            Err(e) => error!(job = name, error = %e, "job failed"),
        }
    }
}

async fn partition_maintainer(pool: PgPool) -> Result<()> {
    // Create next month's partition if it doesn't exist.
    let sql = r#"
        DO $$
        DECLARE
            start_ts TIMESTAMPTZ := date_trunc('month', now()) + interval '1 month';
            end_ts   TIMESTAMPTZ := start_ts + interval '1 month';
            suffix   TEXT := to_char(start_ts, 'YYYYMM');
        BEGIN
            EXECUTE format(
                'CREATE TABLE IF NOT EXISTS audit_events_%s PARTITION OF audit_events FOR VALUES FROM (%L) TO (%L)',
                suffix, start_ts, end_ts
            );
            EXECUTE format(
                'CREATE TABLE IF NOT EXISTS device_checkins_%s PARTITION OF device_checkins FOR VALUES FROM (%L) TO (%L)',
                suffix, start_ts, end_ts
            );
        END $$;
    "#;
    sqlx::query(sql).execute(&pool).await?;
    Ok(())
}

async fn audit_verifier(pool: PgPool) -> Result<()> {
    let tenants: Vec<uuid::Uuid> = sqlx::query_scalar!(
        r#"SELECT id FROM tenants WHERE deleted_at IS NULL"#
    )
    .fetch_all(&pool)
    .await?;

    for t in tenants {
        match uem_audit_service::verify_chain(&pool, t).await {
            Ok(()) => info!(tenant=%t, "audit chain ok"),
            Err(bad_id) => error!(tenant=%t, %bad_id, "audit chain mismatch"),
        }
    }
    Ok(())
}

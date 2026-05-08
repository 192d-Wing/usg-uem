//! Tracing + metrics initialization.
//!
//! - Structured JSON logs to stdout, filtered by `RUST_LOG`.
//! - Prometheus metrics exposed on a separate listener (the api-server
//!   crate is responsible for serving the scrape endpoint).
//! - OpenTelemetry export is wired in via env (`OTEL_EXPORTER_OTLP_ENDPOINT`)
//!   when the api-server crate enables the `otel` feature.

use anyhow::Result;
use metrics_exporter_prometheus::{PrometheusBuilder, PrometheusHandle};
use once_cell::sync::OnceCell;
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

static METRICS_HANDLE: OnceCell<PrometheusHandle> = OnceCell::new();

pub fn init_logging() -> Result<()> {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,sqlx=warn,tower_http=info"));

    let fmt_layer = fmt::layer()
        .with_target(true)
        .with_thread_ids(false)
        .with_line_number(false)
        .json();

    tracing_subscriber::registry()
        .with(filter)
        .with(fmt_layer)
        .try_init()
        .map_err(|e| anyhow::anyhow!("failed to init tracing: {e}"))?;

    Ok(())
}

pub fn init_metrics() -> Result<&'static PrometheusHandle> {
    let handle = PrometheusBuilder::new().install_recorder()?;
    let h = METRICS_HANDLE.get_or_init(|| handle);
    Ok(h)
}

pub fn metrics_handle() -> Option<&'static PrometheusHandle> {
    METRICS_HANDLE.get()
}

//! JSON tracing init for the agent. Emits to stdout in dev; production
//! also writes to ETW (TODO(prod): bind a tracing layer to TraceLogging).
//!
//! Includes a secrets scrubber (TODO(prod): regex-strip enrollment tokens
//! and certificate PEMs from log fields before they leave the process).

use anyhow::Result;
use tracing_subscriber::{fmt, layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

pub fn init() -> Result<()> {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,uem_agent=debug,reqwest=warn"));

    tracing_subscriber::registry()
        .with(filter)
        .with(fmt::layer().json().with_current_span(true).with_span_list(false))
        .try_init()
        .map_err(|e| anyhow::anyhow!("logging init failed: {e}"))?;
    Ok(())
}

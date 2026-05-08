use std::time::Duration;

use anyhow::Result;
use tracing::info;

mod app_state;
mod config;
mod errors;
mod openapi;
mod routes;

use app_state::AppState;

#[tokio::main]
async fn main() -> Result<()> {
    let _ = dotenvy::dotenv();
    uem_telemetry::init_logging()?;
    let _ = uem_telemetry::init_metrics();

    let cfg = config::AppConfig::from_env()?;
    info!(bind = %cfg.bind_addr, env = %cfg.app_env, "api-server starting");

    let pool = uem_db::connect(&uem_db::DbConfig {
        url: cfg.database_url.clone(),
        max_connections: cfg.database_max_connections,
        acquire_timeout: Duration::from_secs(10),
    })
    .await?;
    uem_db::run_migrations(&pool).await?;

    let state = AppState::build(cfg.clone(), pool).await?;
    let router = routes::build_router(state);

    let listener = tokio::net::TcpListener::bind(&cfg.bind_addr).await?;
    info!(bind = %cfg.bind_addr, "api-server listening");
    axum::serve(listener, router.into_make_service_with_connect_info::<std::net::SocketAddr>()).await?;
    Ok(())
}

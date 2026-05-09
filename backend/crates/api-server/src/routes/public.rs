//! Public, unauthenticated endpoints: health, version, openapi spec.

use axum::{
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Json},
    routing::get,
    Router,
};
use serde_json::json;
use utoipa::OpenApi;

use crate::{app_state::AppState, openapi::ApiDoc};

pub fn router() -> Router<AppState> {
    Router::new().route("/healthz", get(healthz)).route("/livez", get(livez))
}

pub fn v1_public_router() -> Router<AppState> {
    Router::new()
        .route("/version", get(version))
        .route("/openapi.json", get(openapi_json))
}

async fn healthz(State(state): State<AppState>) -> impl IntoResponse {
    match sqlx::query_scalar!("SELECT 1::int4").fetch_one(&state.pool).await {
        Ok(_) => (StatusCode::OK, "ok"),
        Err(_) => (StatusCode::SERVICE_UNAVAILABLE, "db unavailable"),
    }
}

async fn livez() -> impl IntoResponse {
    (StatusCode::OK, "ok")
}

async fn version() -> impl IntoResponse {
    Json(json!({
        "service": "usg-uem-api-server",
        "version": env!("CARGO_PKG_VERSION"),
        "rust_version": env!("CARGO_PKG_RUST_VERSION"),
    }))
}

async fn openapi_json() -> impl IntoResponse {
    Json(ApiDoc::openapi())
}

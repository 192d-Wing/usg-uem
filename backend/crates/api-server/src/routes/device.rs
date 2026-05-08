//! Device API endpoints (`/api/v1/device/...`).
//!
//! In production these run on a dedicated mTLS listener. In dev the same
//! axum process serves them; auth is gated by `X-Device-Id` header until
//! mTLS termination is wired in.

use std::net::SocketAddr;

use axum::{
    extract::{ConnectInfo, Path, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use ipnetwork::IpNetwork;
use uem_auth::DevicePrincipal;
use uem_device_service::{checkin, enrollment};
use uuid::Uuid;

use crate::{app_state::AppState, errors::AppError};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/enroll", post(enroll))
        .route("/checkin", post(do_checkin))
        .route("/status", post(submit_status))
        .route("/actions/:id/result", post(report_action_result))
        .route("/policy/:version", get(get_policy_bundle))
}

async fn enroll(
    State(state): State<AppState>,
    Json(req): Json<shared_types::enrollment::EnrollRequest>,
) -> Result<Json<shared_types::enrollment::EnrollResponse>, AppError> {
    let cfg = enrollment::EnrollmentConfig {
        token_pepper: state.cfg.enrollment_token_pepper.clone(),
        first_checkin_in_secs: state.cfg.first_checkin_interval.as_secs(),
    };
    let resp = enrollment::enroll(&state.pool, &cfg, req).await?;
    Ok(Json(resp))
}

async fn do_checkin(
    State(state): State<AppState>,
    principal: DevicePrincipal,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(req): Json<shared_types::checkin::CheckInRequest>,
) -> Result<Json<shared_types::checkin::CheckInResponse>, AppError> {
    let cfg = checkin::CheckInConfig {
        default_interval_secs: state.cfg.default_checkin_interval.as_secs(),
        clock_skew_tolerance_secs: state.cfg.clock_skew_tolerance.as_secs() as i64,
        cdn_base_url: state.cfg.cdn_base_url.clone(),
        cdn_signed_url_ttl_secs: state.cfg.cdn_signed_url_ttl.as_secs(),
    };

    let client_ip: Option<IpNetwork> = Some(addr.ip().into());

    let mut outcome = checkin::handle_checkin(
        &state.pool,
        &cfg,
        principal.device_id,
        principal.tenant_id,
        client_ip,
        &req,
    )
    .await?;

    // Sign canonical body with the management Ed25519 key.
    if let Some(signer) = &state.signer {
        let sig = signer.sign(&outcome.canonical_body);
        outcome.response.signature = format!("ed25519:{}", hex::encode(sig));
    } else {
        outcome.response.signature = "unsigned-dev-mode".to_string();
    }

    Ok(Json(outcome.response))
}

async fn submit_status(
    State(state): State<AppState>,
    principal: DevicePrincipal,
    Json(report): Json<shared_types::status::StatusReport>,
) -> Result<StatusCode, AppError> {
    if report.device_id != principal.device_id {
        return Err(AppError::Forbidden);
    }
    checkin::ingest_status(&state.pool, principal.tenant_id, principal.device_id, &report).await?;
    Ok(StatusCode::ACCEPTED)
}

async fn report_action_result(
    State(state): State<AppState>,
    principal: DevicePrincipal,
    Path(action_id): Path<Uuid>,
    Json(result): Json<shared_types::remote_action::RemoteActionResult>,
) -> Result<StatusCode, AppError> {
    let new_state = match result.state {
        shared_types::remote_action::RemoteActionState::Completed => "completed",
        shared_types::remote_action::RemoteActionState::Failed => "failed",
        shared_types::remote_action::RemoteActionState::Running => "running",
        _ => "queued",
    };
    let updated = sqlx::query!(
        r#"
        UPDATE remote_actions
        SET state = $3, completed_at = CASE WHEN $3 IN ('completed','failed') THEN now() ELSE completed_at END,
            result = $4
        WHERE id = $1 AND device_id = $2
        "#,
        action_id,
        principal.device_id,
        new_state,
        result.result,
    )
    .execute(&state.pool)
    .await?
    .rows_affected();

    if updated == 0 {
        return Err(AppError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn get_policy_bundle(
    State(_state): State<AppState>,
    _principal: DevicePrincipal,
    Path(_version): Path<i32>,
) -> Result<StatusCode, AppError> {
    // TODO(prod): stream the canonical-JSON bundle for the requested version,
    // signed and content-addressed. MVP returns 501.
    Err(AppError::Internal("policy bundle endpoint not yet implemented".into()))
}

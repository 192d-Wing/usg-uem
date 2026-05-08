//! Admin API endpoints (`/api/v1/admin/...`).
//!
//! All routes require an `AdminPrincipal` (extracted by `uem-auth`) and
//! enforce per-route permission codes from `uem_auth::permissions`.

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use uem_auth::{permissions as perms, AdminPrincipal};
use uem_device_service::tokens;
use uuid::Uuid;

use shared_types::api::{
    ApplicationDto, ApplicationVersionDto, AssignmentDto, AuditEventDto,
    CreateApplicationRequest, CreateApplicationVersionRequest, CreateAssignmentRequest,
    DeviceSummary, PackageMetadataDto, PackageMetadataRequest,
};

use crate::{app_state::AppState, errors::AppError};

pub fn router() -> Router<AppState> {
    Router::new()
        // Devices
        .route("/devices", get(list_devices))
        .route("/devices/:id", get(get_device))
        .route("/devices/:id/actions", post(queue_action))
        // Applications
        .route("/applications", get(list_applications).post(create_application))
        .route("/applications/:id", get(get_application))
        .route("/applications/:id/versions", post(create_application_version))
        .route(
            "/application-versions/:vid/package",
            post(upsert_package_metadata),
        )
        .route("/application-assignments", post(create_application_assignment))
        // Enrollment tokens
        .route(
            "/enrollment-profiles/:id/tokens",
            post(mint_enrollment_token),
        )
        // Audit
        .route("/audit-events", get(search_audit_events))
}

// ─── Devices ──────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct ListDevicesQuery {
    pub limit: Option<i64>,
    pub q: Option<String>,
}

async fn list_devices(
    State(state): State<AppState>,
    principal: AdminPrincipal,
    Query(q): Query<ListDevicesQuery>,
) -> Result<Json<Vec<DeviceSummary>>, AppError> {
    perms::require(&principal, perms::DEVICES_READ).map_err(|_| AppError::Forbidden)?;
    let limit = q.limit.unwrap_or(100).clamp(1, 500);
    let pattern = q
        .q
        .as_ref()
        .map(|s| format!("%{}%", s.replace('%', "\\%").replace('_', "\\_")));

    let rows = sqlx::query!(
        r#"
        SELECT id, tenant_id, hostname, serial_number, os_family, os_version, os_build,
               agent_version, compliance_state, last_checkin_at, is_retired
        FROM devices
        WHERE tenant_id = $1
          AND ($3::text IS NULL OR hostname ILIKE $3 OR serial_number ILIKE $3)
        ORDER BY last_checkin_at DESC NULLS LAST
        LIMIT $2
        "#,
        principal.tenant_id,
        limit,
        pattern,
    )
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(
        rows.into_iter()
            .map(|r| DeviceSummary {
                id: r.id,
                tenant_id: r.tenant_id,
                hostname: r.hostname,
                serial_number: r.serial_number,
                os_family: r.os_family,
                os_version: r.os_version,
                os_build: r.os_build,
                agent_version: r.agent_version,
                compliance_state: r.compliance_state,
                last_checkin_at: r.last_checkin_at,
                is_retired: r.is_retired,
            })
            .collect(),
    ))
}

async fn get_device(
    State(state): State<AppState>,
    principal: AdminPrincipal,
    Path(id): Path<Uuid>,
) -> Result<Json<DeviceSummary>, AppError> {
    perms::require(&principal, perms::DEVICES_READ).map_err(|_| AppError::Forbidden)?;

    let row = sqlx::query!(
        r#"
        SELECT id, tenant_id, hostname, serial_number, os_family, os_version, os_build,
               agent_version, compliance_state, last_checkin_at, is_retired
        FROM devices
        WHERE id = $1 AND tenant_id = $2
        "#,
        id,
        principal.tenant_id,
    )
    .fetch_optional(&state.pool)
    .await?
    .ok_or(AppError::NotFound)?;

    Ok(Json(DeviceSummary {
        id: row.id,
        tenant_id: row.tenant_id,
        hostname: row.hostname,
        serial_number: row.serial_number,
        os_family: row.os_family,
        os_version: row.os_version,
        os_build: row.os_build,
        agent_version: row.agent_version,
        compliance_state: row.compliance_state,
        last_checkin_at: row.last_checkin_at,
        is_retired: row.is_retired,
    }))
}

#[derive(Debug, Deserialize)]
pub struct QueueActionRequest {
    pub kind: String,
    #[serde(default)]
    pub params: serde_json::Value,
}

#[derive(Debug, serde::Serialize)]
pub struct QueueActionResponse {
    pub id: Uuid,
}

async fn queue_action(
    State(state): State<AppState>,
    principal: AdminPrincipal,
    Path(device_id): Path<Uuid>,
    Json(req): Json<QueueActionRequest>,
) -> Result<(StatusCode, Json<QueueActionResponse>), AppError> {
    perms::require(&principal, perms::DEVICES_WRITE).map_err(|_| AppError::Forbidden)?;

    // Confirm device belongs to this tenant.
    let dev = sqlx::query!(
        r#"SELECT id FROM devices WHERE id = $1 AND tenant_id = $2"#,
        device_id,
        principal.tenant_id,
    )
    .fetch_optional(&state.pool)
    .await?
    .ok_or(AppError::NotFound)?;

    let mut tx = state.pool.begin().await?;
    let row = sqlx::query!(
        r#"
        INSERT INTO remote_actions (tenant_id, device_id, kind, params, requested_by)
        VALUES ($1,$2,$3,$4,$5)
        RETURNING id
        "#,
        principal.tenant_id,
        dev.id,
        req.kind,
        req.params,
        principal.user_id,
    )
    .fetch_one(&mut *tx)
    .await?;

    uem_audit_service::write(
        &mut tx,
        uem_audit_service::AuditWrite {
            tenant_id: principal.tenant_id,
            actor_kind: uem_audit_service::ActorKind::Admin,
            actor_id: Some(principal.user_id),
            action: "remote_action.queue".into(),
            resource_kind: Some("device".into()),
            resource_id: Some(dev.id),
            client_ip: None,
            user_agent: None,
            before: None,
            after: Some(serde_json::json!({ "kind": req.kind })),
        },
    )
    .await?;

    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(QueueActionResponse { id: row.id })))
}

// ─── Applications ─────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct ListAppsQuery {
    pub limit: Option<i64>,
}

async fn list_applications(
    State(state): State<AppState>,
    principal: AdminPrincipal,
    Query(q): Query<ListAppsQuery>,
) -> Result<Json<Vec<ApplicationDto>>, AppError> {
    perms::require(&principal, perms::APPLICATIONS_READ).map_err(|_| AppError::Forbidden)?;
    let limit = q.limit.unwrap_or(100).clamp(1, 500);
    let apps = uem_app_service::list_applications(&state.pool, principal.tenant_id, limit).await?;
    Ok(Json(apps))
}

async fn create_application(
    State(state): State<AppState>,
    principal: AdminPrincipal,
    Json(req): Json<CreateApplicationRequest>,
) -> Result<(StatusCode, Json<ApplicationDto>), AppError> {
    perms::require(&principal, perms::APPLICATIONS_WRITE).map_err(|_| AppError::Forbidden)?;
    let app = uem_app_service::create_application(
        &state.pool,
        principal.tenant_id,
        principal.user_id,
        req,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(app)))
}

async fn get_application(
    State(state): State<AppState>,
    principal: AdminPrincipal,
    Path(id): Path<Uuid>,
) -> Result<Json<ApplicationDto>, AppError> {
    perms::require(&principal, perms::APPLICATIONS_READ).map_err(|_| AppError::Forbidden)?;
    let app = uem_app_service::get_application(&state.pool, principal.tenant_id, id).await?;
    Ok(Json(app))
}

async fn create_application_version(
    State(state): State<AppState>,
    principal: AdminPrincipal,
    Path(application_id): Path<Uuid>,
    Json(req): Json<CreateApplicationVersionRequest>,
) -> Result<(StatusCode, Json<ApplicationVersionDto>), AppError> {
    perms::require(&principal, perms::APPLICATIONS_WRITE).map_err(|_| AppError::Forbidden)?;
    let v = uem_app_service::create_version(
        &state.pool,
        principal.tenant_id,
        application_id,
        req,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(v)))
}

async fn upsert_package_metadata(
    State(state): State<AppState>,
    principal: AdminPrincipal,
    Path(version_id): Path<Uuid>,
    Json(req): Json<PackageMetadataRequest>,
) -> Result<Json<PackageMetadataDto>, AppError> {
    perms::require(&principal, perms::APPLICATIONS_WRITE).map_err(|_| AppError::Forbidden)?;
    let pkg = uem_app_service::upsert_package_metadata(
        &state.pool,
        principal.tenant_id,
        principal.user_id,
        version_id,
        req,
    )
    .await?;
    Ok(Json(pkg))
}

async fn create_application_assignment(
    State(state): State<AppState>,
    principal: AdminPrincipal,
    Json(req): Json<CreateAssignmentRequest>,
) -> Result<(StatusCode, Json<AssignmentDto>), AppError> {
    perms::require(&principal, perms::APPLICATIONS_ASSIGN).map_err(|_| AppError::Forbidden)?;
    let a = uem_app_service::create_assignment(
        &state.pool,
        principal.tenant_id,
        principal.user_id,
        req,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(a)))
}

// ─── Enrollment tokens ────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct MintTokenRequest {
    /// Lifetime in seconds (default: 24h).
    pub lifetime_secs: Option<i64>,
    pub max_uses: Option<i32>,
}

#[derive(Debug, serde::Serialize)]
pub struct MintTokenResponse {
    pub token_id: Uuid,
    /// Wire token. Returned exactly once — store it client-side.
    pub token: String,
    pub expires_at: chrono::DateTime<chrono::Utc>,
}

async fn mint_enrollment_token(
    State(state): State<AppState>,
    principal: AdminPrincipal,
    Path(profile_id): Path<Uuid>,
    Json(req): Json<MintTokenRequest>,
) -> Result<(StatusCode, Json<MintTokenResponse>), AppError> {
    perms::require(&principal, perms::ENROLLMENT_WRITE).map_err(|_| AppError::Forbidden)?;

    // Confirm profile belongs to this tenant.
    let profile = sqlx::query!(
        r#"SELECT id, tenant_id FROM enrollment_profiles WHERE id = $1 AND tenant_id = $2"#,
        profile_id,
        principal.tenant_id,
    )
    .fetch_optional(&state.pool)
    .await?
    .ok_or(AppError::NotFound)?;

    let lifetime = req.lifetime_secs.unwrap_or(24 * 3600).clamp(60, 30 * 24 * 3600);
    let max_uses = req.max_uses.unwrap_or(1).clamp(1, 1_000_000);
    let expires_at = chrono::Utc::now() + chrono::Duration::seconds(lifetime);
    let token_id = Uuid::new_v4();
    let (wire, parsed_id, secret) = tokens::generate(token_id);
    let secret_hash =
        uem_crypto::hmac_token_hash(&state.cfg.enrollment_token_pepper, &secret).to_vec();

    let mut tx = state.pool.begin().await?;
    sqlx::query!(
        r#"
        INSERT INTO enrollment_tokens (
            id, tenant_id, profile_id, secret_hash, max_uses,
            not_before, expires_at, created_by
        )
        VALUES ($1,$2,$3,$4,$5, now(), $6, $7)
        "#,
        parsed_id,
        profile.tenant_id,
        profile.id,
        secret_hash,
        max_uses,
        expires_at,
        principal.user_id,
    )
    .execute(&mut *tx)
    .await?;

    uem_audit_service::write(
        &mut tx,
        uem_audit_service::AuditWrite {
            tenant_id: profile.tenant_id,
            actor_kind: uem_audit_service::ActorKind::Admin,
            actor_id: Some(principal.user_id),
            action: "enrollment_token.mint".into(),
            resource_kind: Some("enrollment_token".into()),
            resource_id: Some(parsed_id),
            client_ip: None,
            user_agent: None,
            before: None,
            after: Some(serde_json::json!({
                "profile_id": profile.id,
                "max_uses": max_uses,
                "expires_at": expires_at,
            })),
        },
    )
    .await?;

    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(MintTokenResponse {
            token_id: parsed_id,
            token: wire,
            expires_at,
        }),
    ))
}

// ─── Audit ────────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct AuditQuery {
    pub limit: Option<i64>,
    pub action: Option<String>,
    pub resource_kind: Option<String>,
    pub since: Option<chrono::DateTime<chrono::Utc>>,
}

async fn search_audit_events(
    State(state): State<AppState>,
    principal: AdminPrincipal,
    Query(q): Query<AuditQuery>,
) -> Result<Json<Vec<AuditEventDto>>, AppError> {
    perms::require(&principal, perms::AUDIT_READ).map_err(|_| AppError::Forbidden)?;
    let limit = q.limit.unwrap_or(200).clamp(1, 1000);
    let since = q
        .since
        .unwrap_or_else(|| chrono::Utc::now() - chrono::Duration::days(7));

    let rows = sqlx::query!(
        r#"
        SELECT id, tenant_id, occurred_at, actor_kind, actor_id, action,
               resource_kind, resource_id, before, after
        FROM audit_events
        WHERE tenant_id = $1
          AND occurred_at >= $2
          AND ($3::text IS NULL OR action = $3)
          AND ($4::text IS NULL OR resource_kind = $4)
        ORDER BY occurred_at DESC, id DESC
        LIMIT $5
        "#,
        principal.tenant_id,
        since,
        q.action,
        q.resource_kind,
        limit,
    )
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(
        rows.into_iter()
            .map(|r| AuditEventDto {
                id: r.id,
                tenant_id: r.tenant_id,
                occurred_at: r.occurred_at,
                actor_kind: r.actor_kind,
                actor_id: r.actor_id,
                action: r.action,
                resource_kind: r.resource_kind,
                resource_id: r.resource_id,
                before: r.before,
                after: r.after,
            })
            .collect(),
    ))
}

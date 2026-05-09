//! Admin (human) authentication.
//!
//! MVP: in dev (`APP_ENV != "production"`), we accept a header
//! `X-Dev-Admin-Email` and look up the matching `users` row. This makes the
//! local React app usable without an IdP. Production paths require an
//! OIDC-issued JWT.
//!
//! TODO(prod): wire up `jsonwebtoken` with JWKS fetched from the IdP and
//! validated per request, including iss/aud/exp/nbf checks and amr=mfa
//! enforcement.

use axum::{
    extract::{FromRef, FromRequestParts},
    http::request::Parts,
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use sqlx::PgPool;
use tracing::warn;
use uuid::Uuid;

use crate::AdminPrincipal;

#[derive(Debug, Clone)]
pub struct AdminAuthConfig {
    pub allow_dev_header: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum AdminAuthError {
    #[error("missing or invalid credentials")]
    Unauthorized,
    #[error("user disabled")]
    Disabled,
    #[error("internal error")]
    Internal,
}

impl IntoResponse for AdminAuthError {
    fn into_response(self) -> Response {
        let status = match self {
            AdminAuthError::Unauthorized => http::StatusCode::UNAUTHORIZED,
            AdminAuthError::Disabled => http::StatusCode::FORBIDDEN,
            AdminAuthError::Internal => http::StatusCode::INTERNAL_SERVER_ERROR,
        };
        (status, self.to_string()).into_response()
    }
}

/// Resolve the admin principal from request headers + the database.
pub async fn resolve_admin(
    pool: &PgPool,
    cfg: &AdminAuthConfig,
    parts: &Parts,
) -> Result<AdminPrincipal, AdminAuthError> {
    // 1. Bearer token path (TODO(prod))
    if let Some(_auth) = parts.headers.get(http::header::AUTHORIZATION) {
        // TODO(prod): validate JWT and derive AdminPrincipal from claims +
        // role->permission expansion via `users`/`user_roles`/`role_permissions`.
        warn!("OIDC bearer auth not implemented in MVP; falling back to dev header");
    }

    // 2. Dev header path
    if cfg.allow_dev_header {
        if let Some(email) = parts
            .headers
            .get("X-Dev-Admin-Email")
            .and_then(|v| v.to_str().ok())
        {
            return resolve_by_email(pool, email).await;
        }
    }

    Err(AdminAuthError::Unauthorized)
}

async fn resolve_by_email(pool: &PgPool, email: &str) -> Result<AdminPrincipal, AdminAuthError> {
    let row: Option<UserRow> = sqlx::query_as!(
        UserRow,
        r#"
        SELECT id, tenant_id, email::text as "email!", display_name, is_disabled
        FROM users
        WHERE email = $1::citext
        "#,
        email
    )
    .fetch_optional(pool)
    .await
    .map_err(|e| {
        tracing::error!(error=%e, "user lookup failed");
        AdminAuthError::Internal
    })?;

    let row = row.ok_or(AdminAuthError::Unauthorized)?;
    if row.is_disabled {
        return Err(AdminAuthError::Disabled);
    }

    let perms: Vec<String> = sqlx::query_scalar!(
        r#"
        SELECT DISTINCT p.code
        FROM permissions p
        JOIN role_permissions rp ON rp.permission_id = p.id
        JOIN user_roles ur       ON ur.role_id = rp.role_id
        WHERE ur.user_id = $1
        "#,
        row.id
    )
    .fetch_all(pool)
    .await
    .map_err(|e| {
        tracing::error!(error=%e, "permission lookup failed");
        AdminAuthError::Internal
    })?;

    let roles: Vec<String> = sqlx::query_scalar!(
        r#"
        SELECT r.name
        FROM roles r
        JOIN user_roles ur ON ur.role_id = r.id
        WHERE ur.user_id = $1
        "#,
        row.id
    )
    .fetch_all(pool)
    .await
    .map_err(|e| {
        tracing::error!(error=%e, "role lookup failed");
        AdminAuthError::Internal
    })?;

    Ok(AdminPrincipal {
        user_id: row.id,
        tenant_id: row.tenant_id,
        email: row.email,
        roles,
        permissions: perms,
        mfa_amr: None,
    })
}

#[derive(Debug, Deserialize)]
struct UserRow {
    id: Uuid,
    tenant_id: Uuid,
    email: String,
    #[allow(dead_code)]
    display_name: Option<String>,
    is_disabled: bool,
}

/// Axum extractor: requires the request state to expose
/// `Arc<AdminAuthState>`. The api-server crate wires this up.
pub struct AdminAuthState {
    pub pool: PgPool,
    pub cfg: AdminAuthConfig,
}

#[async_trait::async_trait]
impl<S> FromRequestParts<S> for AdminPrincipal
where
    S: Send + Sync,
    AdminAuthState: axum::extract::FromRef<S>,
{
    type Rejection = AdminAuthError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let st = AdminAuthState::from_ref(state);
        resolve_admin(&st.pool, &st.cfg, parts).await
    }
}

impl Clone for AdminAuthState {
    fn clone(&self) -> Self {
        Self {
            pool: self.pool.clone(),
            cfg: self.cfg.clone(),
        }
    }
}

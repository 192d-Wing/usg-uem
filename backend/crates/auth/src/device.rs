//! Device authentication.
//!
//! Production: parsed from the TLS client certificate via a TLS-aware
//! reverse proxy (e.g., envoy/nginx) that surfaces the cert thumbprint in
//! `X-Client-Cert-Thumbprint`, OR via direct rustls integration in axum.
//!
//! MVP: we accept a header `X-Device-Id` gated by config when mTLS is not
//! yet enabled. This is the agent <-> backend integration seam.
//!
//! TODO(prod): replace dev path with rustls/quinn ClientCert extraction or a
//! verified header from a trusted ingress.

use axum::{
    extract::{FromRef, FromRequestParts},
    http::request::Parts,
    response::{IntoResponse, Response},
};
use sqlx::PgPool;
use uuid::Uuid;

use crate::DevicePrincipal;

#[derive(Debug, Clone)]
pub struct DeviceAuthConfig {
    pub allow_dev_header: bool,
    pub require_mtls: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum DeviceAuthError {
    #[error("missing or invalid device credentials")]
    Unauthorized,
    #[error("device retired")]
    Retired,
    #[error("internal error")]
    Internal,
}

impl IntoResponse for DeviceAuthError {
    fn into_response(self) -> Response {
        let status = match self {
            DeviceAuthError::Unauthorized => http::StatusCode::UNAUTHORIZED,
            DeviceAuthError::Retired => http::StatusCode::FORBIDDEN,
            DeviceAuthError::Internal => http::StatusCode::INTERNAL_SERVER_ERROR,
        };
        (status, self.to_string()).into_response()
    }
}

pub async fn resolve_device(
    pool: &PgPool,
    cfg: &DeviceAuthConfig,
    parts: &Parts,
) -> Result<DevicePrincipal, DeviceAuthError> {
    // 1. mTLS path: ingress / rustls extracts a SHA-256 thumbprint.
    if let Some(thumb) = parts
        .headers
        .get("X-Client-Cert-Thumbprint")
        .and_then(|v| v.to_str().ok())
    {
        let bytes = hex_decode(thumb).ok_or(DeviceAuthError::Unauthorized)?;
        return resolve_by_thumbprint(pool, &bytes).await;
    }

    if cfg.require_mtls {
        return Err(DeviceAuthError::Unauthorized);
    }

    // 2. Dev path
    if cfg.allow_dev_header {
        if let Some(id_str) = parts.headers.get("X-Device-Id").and_then(|v| v.to_str().ok()) {
            let device_id: Uuid = id_str.parse().map_err(|_| DeviceAuthError::Unauthorized)?;
            return resolve_by_id(pool, device_id).await;
        }
    }

    Err(DeviceAuthError::Unauthorized)
}

fn hex_decode(s: &str) -> Option<Vec<u8>> {
    let s = s.trim().trim_start_matches("0x");
    let s = s.replace(':', "").replace('-', "");
    hex::decode(s).ok()
}

async fn resolve_by_id(pool: &PgPool, id: Uuid) -> Result<DevicePrincipal, DeviceAuthError> {
    let row = sqlx::query!(
        r#"SELECT id, tenant_id, is_retired FROM devices WHERE id = $1"#,
        id
    )
    .fetch_optional(pool)
    .await
    .map_err(|e| {
        tracing::error!(error=%e, "device lookup failed");
        DeviceAuthError::Internal
    })?
    .ok_or(DeviceAuthError::Unauthorized)?;

    if row.is_retired {
        return Err(DeviceAuthError::Retired);
    }

    Ok(DevicePrincipal {
        device_id: row.id,
        tenant_id: row.tenant_id,
        cert_thumbprint: None,
    })
}

async fn resolve_by_thumbprint(
    pool: &PgPool,
    thumb: &[u8],
) -> Result<DevicePrincipal, DeviceAuthError> {
    let row = sqlx::query!(
        r#"
        SELECT d.id as device_id, d.tenant_id as tenant_id, d.is_retired as is_retired
        FROM device_identities di
        JOIN devices d ON d.id = di.device_id
        WHERE di.cert_thumbprint_sha256 = $1
          AND di.revoked_at IS NULL
          AND now() BETWEEN di.not_before AND di.not_after
        "#,
        thumb
    )
    .fetch_optional(pool)
    .await
    .map_err(|e| {
        tracing::error!(error=%e, "device cert lookup failed");
        DeviceAuthError::Internal
    })?
    .ok_or(DeviceAuthError::Unauthorized)?;

    if row.is_retired {
        return Err(DeviceAuthError::Retired);
    }

    let mut tb = [0u8; 32];
    if thumb.len() == 32 {
        tb.copy_from_slice(thumb);
    }
    Ok(DevicePrincipal {
        device_id: row.device_id,
        tenant_id: row.tenant_id,
        cert_thumbprint: if thumb.len() == 32 { Some(tb) } else { None },
    })
}

#[derive(Clone)]
pub struct DeviceAuthState {
    pub pool: PgPool,
    pub cfg: DeviceAuthConfig,
}

#[async_trait::async_trait]
impl<S> FromRequestParts<S> for DevicePrincipal
where
    S: Send + Sync,
    DeviceAuthState: axum::extract::FromRef<S>,
{
    type Rejection = DeviceAuthError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let st = DeviceAuthState::from_ref(state);
        resolve_device(&st.pool, &st.cfg, parts).await
    }
}

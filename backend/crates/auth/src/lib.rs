//! Authentication and authorization.
//!
//! Two principal kinds:
//!   * `AdminPrincipal` — derived from an OIDC-issued JWT presented in the
//!     `Authorization: Bearer ...` header.
//!   * `DevicePrincipal` — derived from the mTLS client certificate (in
//!     prod) or, in dev, from an `X-Dev-Device-Id` header gated by the
//!     `APP_ENV != "production"` runtime check.

pub mod abac;
pub mod admin;
pub mod device;
pub mod permissions;
pub mod secrets;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminPrincipal {
    pub user_id: Uuid,
    pub tenant_id: Uuid,
    pub email: String,
    pub roles: Vec<String>,
    pub permissions: Vec<String>,
    pub mfa_amr: Option<Vec<String>>,
}

#[derive(Debug, Clone)]
pub struct DevicePrincipal {
    pub device_id: Uuid,
    pub tenant_id: Uuid,
    pub cert_thumbprint: Option<[u8; 32]>,
}

impl AdminPrincipal {
    pub fn has_permission(&self, code: &str) -> bool {
        self.permissions.iter().any(|c| c == code)
    }
}

//! Enrollment exchange types.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct EnrollRequest {
    /// Token in `usg1.<token_id>.<secret>` format.
    pub enrollment_token: String,
    /// Optional CSR for the device identity certificate (PEM).
    /// MVP: if absent, the server returns a server-generated keypair stub.
    pub csr_pem: Option<String>,
    pub agent_version: String,
    pub platform: PlatformInfo,
    pub hardware: HardwareInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PlatformInfo {
    pub os: String,         // 'windows', 'macos', 'linux', ...
    pub build: String,      // e.g. '10.0.26200.1234'
    pub arch: String,       // 'x64','arm64',...
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct HardwareInfo {
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    pub serial: Option<String>,
    pub uuid: Option<String>,
    pub hostname: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct EnrollResponse {
    pub device_id: Uuid,
    pub tenant_id: Uuid,
    /// PEM-encoded device certificate (issued by internal CA in prod, stub in MVP).
    pub device_cert_pem: String,
    /// Internal CA chain (PEM bundle).
    pub ca_chain_pem: String,
    /// First check-in delay in seconds.
    pub first_checkin_in_secs: u64,
    pub issued_at: DateTime<Utc>,
}

//! Check-in request/response wire types.
//!
//! These objects cross the agent <-> management boundary and form the spine
//! of the pull model. Treat them as a stable schema; bump the API major
//! version before making breaking changes.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CheckInRequest {
    pub device_id: Uuid,
    pub agent_version: String,
    pub os_build: String,
    /// Last successfully applied state, allows server to skip work.
    pub last_known: Option<LastKnownState>,
    /// Random 32-byte nonce, base64-encoded. Used for replay protection.
    pub nonce: String,
    /// Client wall-clock at request build. Server allows ±5 min skew.
    pub client_timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct LastKnownState {
    pub policy_version: i32,
    pub applied_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CheckInResponse {
    pub next_checkin_in_secs: u64,
    pub policy: Option<PolicyHandle>,
    #[serde(default)]
    pub app_assignments: Vec<AppAssignment>,
    #[serde(default)]
    pub update_assignments: Vec<UpdateAssignment>,
    #[serde(default)]
    pub remote_actions: Vec<RemoteActionItem>,
    #[serde(default)]
    pub cdn_endpoints: Vec<CdnEndpoint>,
    pub server_time: DateTime<Utc>,
    /// Detached Ed25519 signature over the canonical-JSON form of this
    /// response with `signature` set to empty string.
    pub signature: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PolicyHandle {
    pub version: i32,
    pub url: String,
    pub sha256: String,
    pub signature: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AppAssignment {
    pub assignment_id: Uuid,
    pub application_id: Uuid,
    pub application_version_id: Uuid,
    pub name: String,
    pub version: String,
    pub intent: AppIntent,
    pub package: PackageHandle,
    pub install: InstallSpec,
    pub uninstall: Option<InstallSpec>,
    #[serde(default)]
    pub detection: Vec<DetectionRule>,
    #[serde(default)]
    pub requirements: Vec<RequirementRule>,
    pub restart: RestartBehavior,
    #[serde(default)]
    pub return_codes: Vec<ReturnCodeMapping>,
    pub deadline: Option<DateTime<Utc>>,
    pub priority: i32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AppIntent {
    Required,
    Available,
    Uninstall,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PackageHandle {
    pub url: String,
    pub sha256: String,
    pub size_bytes: u64,
    pub signature: Option<String>,
    pub file_name: Option<String>,
    pub content_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct InstallSpec {
    pub context: InstallContext,
    pub command: String,
    pub timeout_secs: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum InstallContext {
    System,
    User,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RestartBehavior {
    Never,
    IfRequired,
    Always,
    Soft,
    Hard,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DetectionRule {
    Msi { product_code: String, min_version: Option<String> },
    File { path: String, min_version: Option<String>, exists: Option<bool> },
    Registry { hive: String, key: String, value: Option<String>, expected: Option<String> },
    Script { language: String, body: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RequirementRule {
    OsMinBuild { value: String },
    DiskFreeMinBytes { value: u64 },
    RamMinBytes { value: u64 },
    Arch { value: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ReturnCodeMapping {
    pub code: i32,
    pub result: ReturnCodeResult,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReturnCodeResult {
    Success,
    SoftReboot,
    HardReboot,
    Retry,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct UpdateAssignment {
    pub update_id: Uuid,
    pub upstream_id: String,
    pub kind: String,
    pub deadline: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RemoteActionItem {
    pub id: Uuid,
    pub kind: String,
    pub params: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CdnEndpoint {
    pub kind: String,        // 'primary','fallback','disconnected_mirror',...
    pub base_url: String,
    pub priority: i32,
}

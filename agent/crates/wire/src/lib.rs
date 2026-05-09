//! Wire types: agent-side mirror of the request/response shapes the backend
//! exposes under `/api/v1/device/*`. Field names and types match
//! `backend/crates/shared-types/src/{enrollment,checkin,status}.rs`
//! exactly. Drift will surface as a 422 from the api-server (we caught
//! that during the M3 smoke test); long-term, the M6 integration test
//! pass will assert this round-trip across both crates.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// ─── Enrollment ──────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnrollRequest {
    pub enrollment_token: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub csr_pem: Option<String>,
    pub agent_version: String,
    pub platform: PlatformInfo,
    pub hardware: HardwareInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformInfo {
    pub os: String,
    pub build: String,
    pub arch: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareInfo {
    pub hostname: String,
    pub serial: String,
    pub manufacturer: String,
    pub model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnrollResponse {
    pub device_id: Uuid,
    pub tenant_id: Uuid,
    pub device_cert_pem: String,
    pub ca_chain_pem: String,
    pub first_checkin_in_secs: u64,
    pub issued_at: DateTime<Utc>,
}

// ─── Check-in ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckInRequest {
    pub device_id: Uuid,
    pub agent_version: String,
    pub os_build: String,
    pub last_known: Option<LastKnownState>,
    pub nonce: String,
    pub client_timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LastKnownState {
    pub policy_version: i32,
    pub applied_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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
    pub signature: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyHandle {
    pub version: i32,
    pub url: String,
    pub sha256: String,
    pub signature: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AppIntent {
    Required,
    Available,
    Uninstall,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageHandle {
    pub url: String,
    pub sha256: String,
    pub size_bytes: u64,
    pub signature: Option<String>,
    pub file_name: Option<String>,
    pub content_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallSpec {
    pub context: InstallContext,
    pub command: String,
    pub timeout_secs: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum InstallContext {
    System,
    User,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RestartBehavior {
    Never,
    IfRequired,
    Force,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReturnCodeMapping {
    pub code: i32,
    pub result: ReturnCodeResult,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReturnCodeResult {
    Success,
    SoftReboot,
    HardReboot,
    Failure,
    Retry,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DetectionRule {
    Msi { product_code: String, min_version: Option<String> },
    File { path: String, min_version: Option<String>, exists: Option<bool> },
    Registry { hive: String, key: String, value: Option<String>, expected: Option<String> },
    Script { language: String, body: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RequirementRule {
    OsMinBuild { value: String },
    DiskFreeMinBytes { value: u64 },
    RamMinBytes { value: u64 },
    Arch { value: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateAssignment {
    pub update_id: Uuid,
    pub upstream_id: String,
    pub kind: String,
    pub deadline: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteActionItem {
    pub id: Uuid,
    pub kind: String,
    pub params: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CdnEndpoint {
    pub kind: String,
    pub base_url: String,
    pub priority: i32,
}

// ─── Status report ───────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusReport {
    pub device_id: Uuid,
    pub agent_version: String,
    pub reported_at: DateTime<Utc>,
    #[serde(default)]
    pub deployment_status: Vec<DeploymentStatusItem>,
    #[serde(default)]
    pub update_status: Vec<UpdateStatusItem>,
    pub inventory: Option<InventorySnapshot>,
    pub compliance: Option<ComplianceSnapshot>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeploymentStatusItem {
    pub assignment_id: Uuid,
    pub state: DeploymentState,
    pub exit_code: Option<i32>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
    pub logs_ref: Option<String>,
    pub attempt: i32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DeploymentState {
    Pending,
    Downloading,
    Installing,
    Installed,
    Failed,
    Uninstalling,
    Uninstalled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateStatusItem {
    pub upstream_id: String,
    /// One of 'installed','required','pending_reboot','failed','not_applicable','deferred'.
    pub state: String,
    pub error_code: Option<String>,
    pub last_attempt_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InventorySnapshot {
    pub tpm_present: Option<bool>,
    pub secure_boot: Option<bool>,
    pub bitlocker_state: Option<String>,
    pub cpu_model: Option<String>,
    pub cpu_cores: Option<i32>,
    pub ram_bytes: Option<i64>,
    #[serde(default)]
    pub network_adapters: serde_json::Value,
    #[serde(default)]
    pub disks: serde_json::Value,
    #[serde(default)]
    pub installed_apps: serde_json::Value,
    #[serde(default)]
    pub installed_updates: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComplianceSnapshot {
    /// One of 'compliant','non_compliant','grace','error'.
    pub overall_state: String,
    #[serde(default)]
    pub findings: serde_json::Value,
}

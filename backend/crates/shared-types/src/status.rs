//! Bulk status payloads sent by the agent after work completes.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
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

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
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

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum DeploymentState {
    Pending,
    Downloading,
    Installing,
    Installed,
    Failed,
    Retrying,
    Superseded,
    Uninstalled,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct UpdateStatusItem {
    pub upstream_id: String,
    pub state: String, // 'installed','required','pending_reboot','failed','not_applicable','deferred'
    pub error_code: Option<String>,
    pub last_attempt_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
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
    #[serde(default)]
    pub local_users: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ComplianceSnapshot {
    pub overall_state: String, // 'compliant','non_compliant','grace','error'
    #[serde(default)]
    pub findings: serde_json::Value,
}

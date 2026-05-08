//! Admin-API DTOs (subset).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DeviceSummary {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub hostname: String,
    pub serial_number: Option<String>,
    pub os_family: String,
    pub os_version: Option<String>,
    pub os_build: Option<String>,
    pub agent_version: Option<String>,
    pub compliance_state: String,
    pub last_checkin_at: Option<DateTime<Utc>>,
    pub is_retired: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PageCursor {
    pub limit: u32,
    pub cursor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[aliases(DevicePage = Page<DeviceSummary>)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CreateApplicationRequest {
    pub name: String,
    pub publisher: Option<String>,
    pub description: Option<String>,
    pub category: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ApplicationDto {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub name: String,
    pub publisher: Option<String>,
    pub description: Option<String>,
    pub category: Option<String>,
    pub is_archived: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CreateApplicationVersionRequest {
    pub version: String,
    pub architecture: String,
    pub install_command: String,
    pub uninstall_command: Option<String>,
    pub install_context: String,
    pub install_timeout_secs: i32,
    pub restart_behavior: String,
    #[serde(default)]
    pub return_codes: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ApplicationVersionDto {
    pub id: Uuid,
    pub application_id: Uuid,
    pub version: String,
    pub architecture: String,
    pub install_command: String,
    pub uninstall_command: Option<String>,
    pub install_context: String,
    pub install_timeout_secs: i32,
    pub restart_behavior: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PackageMetadataRequest {
    pub object_key: String,
    pub size_bytes: i64,
    /// hex-encoded SHA-256
    pub sha256_hex: String,
    pub file_name: Option<String>,
    pub content_type: Option<String>,
    /// hex-encoded Ed25519 signature, optional.
    pub signature_hex: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PackageMetadataDto {
    pub id: Uuid,
    pub application_version_id: Uuid,
    pub object_key: String,
    pub size_bytes: i64,
    pub sha256_hex: String,
    pub file_name: Option<String>,
    pub content_type: Option<String>,
    pub uploaded_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CreateAssignmentRequest {
    pub application_version_id: Uuid,
    pub group_id: Option<Uuid>,
    pub device_id: Option<Uuid>,
    pub user_id: Option<Uuid>,
    /// 'required','available','uninstall'
    pub intent: String,
    pub priority: Option<i32>,
    pub deadline: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AssignmentDto {
    pub id: Uuid,
    pub application_version_id: Uuid,
    pub group_id: Option<Uuid>,
    pub device_id: Option<Uuid>,
    pub user_id: Option<Uuid>,
    pub intent: String,
    pub priority: i32,
    pub deadline: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AuditEventDto {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub occurred_at: DateTime<Utc>,
    pub actor_kind: String,
    pub actor_id: Option<Uuid>,
    pub action: String,
    pub resource_kind: Option<String>,
    pub resource_id: Option<Uuid>,
    pub before: Option<serde_json::Value>,
    pub after: Option<serde_json::Value>,
}

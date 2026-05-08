//! Policy bundle wire types.
//!
//! A `PolicyBundle` is the signed, declarative document an agent applies.
//! Server-side, the bundle is stored as canonical JSON in `policy_versions.bundle`
//! and signed with the management Ed25519 key.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PolicyBundle {
    pub policy_id: Uuid,
    pub tenant_id: Uuid,
    pub version: i32,
    pub kind: PolicyKind,
    pub os_family: String,
    pub spec: serde_json::Value, // declarative payload, schema per kind
    pub issued_at: chrono::DateTime<chrono::Utc>,
    pub not_after: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PolicyKind {
    Configuration,
    Compliance,
    SecurityBaseline,
}

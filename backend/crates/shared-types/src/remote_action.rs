use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RemoteActionKind {
    Sync,
    Retire,
    WipeProfile,
    Reboot,
    CollectDiagnostics,
    RotateIdentity,
    RefreshInventory,
    ReinstallApps,
    RunRemediation,
    WindowsUpdateScan,
    AppDetectionScan,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RemoteActionResult {
    pub action_id: Uuid,
    pub state: RemoteActionState,
    pub result: Option<serde_json::Value>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RemoteActionState {
    Queued,
    Sent,
    Running,
    Completed,
    Failed,
    Canceled,
}

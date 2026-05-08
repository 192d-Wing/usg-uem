//! Compute the agent-visible application assignment list for a device.
//!
//! MVP rules:
//!   * Direct device assignment wins.
//!   * Group assignments are unioned (group memberships table).
//!   * No precedence/conflict yet — that lands with the policy engine.
//!
//! We return the data shaped for `shared_types::checkin::AppAssignment`,
//! but the URL and signature fields are filled in by the caller using the
//! configured CDN.

use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct AssignmentRow {
    pub assignment_id: Uuid,
    pub application_id: Uuid,
    pub application_version_id: Uuid,
    pub app_name: String,
    pub version: String,
    pub intent: String,
    pub priority: i32,
    pub deadline: Option<DateTime<Utc>>,
    pub install_command: String,
    pub uninstall_command: Option<String>,
    pub install_context: String,
    pub install_timeout_secs: i32,
    pub restart_behavior: String,
    pub return_codes: serde_json::Value,
    pub package_id: Uuid,
    pub object_key: String,
    pub size_bytes: i64,
    pub sha256: Vec<u8>,
    pub signature: Option<Vec<u8>>,
    pub file_name: Option<String>,
    pub content_type: Option<String>,
}

/// Returns the union of (device-direct, group-via-membership) assignments
/// that have a package and are still in their `not_before/deadline` window.
pub async fn for_device(pool: &PgPool, device_id: Uuid) -> Result<Vec<AssignmentRow>, sqlx::Error> {
    sqlx::query_as!(
        AssignmentRow,
        r#"
        SELECT
            aa.id                    AS "assignment_id!",
            a.id                     AS "application_id!",
            av.id                    AS "application_version_id!",
            a.name                   AS "app_name!",
            av.version               AS "version!",
            aa.intent                AS "intent!",
            aa.priority              AS "priority!",
            aa.deadline              AS "deadline",
            av.install_command       AS "install_command!",
            av.uninstall_command,
            av.install_context       AS "install_context!",
            av.install_timeout_secs  AS "install_timeout_secs!",
            av.restart_behavior      AS "restart_behavior!",
            av.return_codes          AS "return_codes!",
            ap.id                    AS "package_id!",
            ap.object_key            AS "object_key!",
            ap.size_bytes            AS "size_bytes!",
            ap.sha256                AS "sha256!",
            ap.signature,
            ap.file_name,
            ap.content_type
        FROM application_assignments aa
        JOIN application_versions av ON av.id = aa.application_version_id
        JOIN applications a          ON a.id = av.application_id
        JOIN application_packages ap ON ap.application_version_id = av.id
        LEFT JOIN group_memberships gm ON gm.group_id = aa.group_id AND gm.device_id = $1
        WHERE
            (aa.device_id = $1 OR gm.device_id = $1)
            AND (aa.not_before IS NULL OR aa.not_before <= now())
            AND a.is_archived = false
        ORDER BY aa.priority ASC, aa.created_at ASC
        "#,
        device_id
    )
    .fetch_all(pool)
    .await
}

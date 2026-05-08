//! Inventory query helpers used by the admin API.

use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Debug, Serialize)]
pub struct DeviceInventoryDto {
    pub device_id: Uuid,
    pub collected_at: chrono::DateTime<chrono::Utc>,
    pub tpm_present: Option<bool>,
    pub secure_boot: Option<bool>,
    pub bitlocker_state: Option<String>,
    pub cpu_model: Option<String>,
    pub cpu_cores: Option<i32>,
    pub ram_bytes: Option<i64>,
    pub network_adapters: serde_json::Value,
    pub disks: serde_json::Value,
    pub installed_apps: serde_json::Value,
    pub installed_updates: serde_json::Value,
    pub local_users: serde_json::Value,
}

pub async fn get(pool: &PgPool, device_id: Uuid) -> Result<Option<DeviceInventoryDto>, sqlx::Error> {
    sqlx::query_as!(
        DeviceInventoryDto,
        r#"
        SELECT device_id as "device_id!",
               collected_at as "collected_at!",
               tpm_present, secure_boot, bitlocker_state,
               cpu_model, cpu_cores, ram_bytes,
               network_adapters as "network_adapters!",
               disks as "disks!",
               installed_apps as "installed_apps!",
               installed_updates as "installed_updates!",
               local_users as "local_users!"
        FROM device_inventory
        WHERE device_id = $1
        "#,
        device_id
    )
    .fetch_optional(pool)
    .await
}

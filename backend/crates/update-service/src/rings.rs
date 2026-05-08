//! Update ring CRUD.

use sqlx::PgPool;
use uuid::Uuid;

use crate::UpdateServiceError;

#[derive(Debug, serde::Serialize)]
pub struct RingDto {
    pub id: Uuid,
    pub name: String,
    pub kind: String,
    pub quality_deferral_days: i32,
    pub feature_deferral_days: i32,
    pub pause_until: Option<chrono::DateTime<chrono::Utc>>,
}

pub async fn list(pool: &PgPool, tenant_id: Uuid) -> Result<Vec<RingDto>, UpdateServiceError> {
    let rows = sqlx::query!(
        r#"
        SELECT id, name, kind, quality_deferral_days, feature_deferral_days, pause_until
        FROM update_rings
        WHERE tenant_id = $1
        ORDER BY name
        "#,
        tenant_id
    )
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| RingDto {
            id: r.id,
            name: r.name,
            kind: r.kind,
            quality_deferral_days: r.quality_deferral_days,
            feature_deferral_days: r.feature_deferral_days,
            pause_until: r.pause_until,
        })
        .collect())
}

//! Append-only audit log with hash-chained rows.
//!
//! Every mutating admin action and every device-affecting decision should
//! call `audit::write(...)`. Rows include a `prev_hash` pointer to the most
//! recent prior row in the same tenant; a background verifier walks the
//! chain.

use chrono::{DateTime, Utc};
use ipnetwork::IpNetwork;
use serde_json::Value;
use sqlx::{PgPool, Postgres, Transaction};
use tracing::error;
use uuid::Uuid;

use uem_crypto::{canonical, hashing};

#[derive(Debug, Clone)]
pub struct AuditWrite {
    pub tenant_id: Uuid,
    pub actor_kind: ActorKind,
    pub actor_id: Option<Uuid>,
    pub action: String,
    pub resource_kind: Option<String>,
    pub resource_id: Option<Uuid>,
    pub client_ip: Option<IpNetwork>,
    pub user_agent: Option<String>,
    pub before: Option<Value>,
    pub after: Option<Value>,
}

#[derive(Debug, Clone, Copy)]
pub enum ActorKind {
    Admin,
    Device,
    System,
}

impl ActorKind {
    fn as_str(self) -> &'static str {
        match self {
            ActorKind::Admin => "admin",
            ActorKind::Device => "device",
            ActorKind::System => "system",
        }
    }
}

/// Insert an audit event using the supplied transaction. The caller is
/// responsible for committing the transaction; auditing remains atomic with
/// the underlying mutation.
pub async fn write(
    tx: &mut Transaction<'_, Postgres>,
    ev: AuditWrite,
) -> Result<Uuid, sqlx::Error> {
    let occurred_at: DateTime<Utc> = Utc::now();

    // Look up previous row hash for this tenant. We use the most recent row
    // by `(occurred_at, id)`; for the first row of a tenant `prev_hash` is
    // 32 zero bytes.
    let prev_hash: Vec<u8> = sqlx::query_scalar!(
        r#"
        SELECT row_hash
        FROM audit_events
        WHERE tenant_id = $1
        ORDER BY occurred_at DESC, id DESC
        LIMIT 1
        "#,
        ev.tenant_id
    )
    .fetch_optional(&mut **tx)
    .await?
    .unwrap_or_else(|| vec![0u8; 32]);

    let id = Uuid::new_v4();

    // Compute row_hash over a canonical JSON of the row content (excluding row_hash itself).
    let body = serde_json::json!({
        "id": id,
        "tenant_id": ev.tenant_id,
        "occurred_at": occurred_at,
        "actor_kind": ev.actor_kind.as_str(),
        "actor_id": ev.actor_id,
        "action": ev.action,
        "resource_kind": ev.resource_kind,
        "resource_id": ev.resource_id,
        "before": ev.before,
        "after": ev.after,
    });
    let canon = canonical::canonicalize(&body);
    let mut to_hash = canon;
    to_hash.extend_from_slice(&prev_hash);
    let row_hash = hashing::sha256(&to_hash).to_vec();

    sqlx::query!(
        r#"
        INSERT INTO audit_events (
            id, tenant_id, occurred_at,
            actor_kind, actor_id,
            action, resource_kind, resource_id,
            client_ip, user_agent,
            before, after,
            prev_hash, row_hash
        ) VALUES (
            $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14
        )
        "#,
        id,
        ev.tenant_id,
        occurred_at,
        ev.actor_kind.as_str(),
        ev.actor_id,
        ev.action,
        ev.resource_kind,
        ev.resource_id,
        ev.client_ip,
        ev.user_agent,
        ev.before,
        ev.after,
        prev_hash,
        row_hash,
    )
    .execute(&mut **tx)
    .await?;

    Ok(id)
}

/// Convenience that opens its own transaction. Use this when the audit row
/// is the only mutation — otherwise prefer `write` inside an existing tx.
pub async fn write_standalone(pool: &PgPool, ev: AuditWrite) -> Result<Uuid, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let id = write(&mut tx, ev).await?;
    tx.commit().await?;
    Ok(id)
}

/// Verify the hash chain for a tenant. Returns `Ok(())` on success, or the
/// id of the first row whose hash does not match its predecessor.
pub async fn verify_chain(pool: &PgPool, tenant_id: Uuid) -> Result<(), Uuid> {
    let rows = sqlx::query!(
        r#"
        SELECT id as "id!", occurred_at as "occurred_at!", actor_kind as "actor_kind!",
               actor_id, action as "action!", resource_kind, resource_id,
               before, after, prev_hash as "prev_hash!", row_hash as "row_hash!"
        FROM audit_events
        WHERE tenant_id = $1
        ORDER BY occurred_at ASC, id ASC
        "#,
        tenant_id
    )
    .fetch_all(pool)
    .await
    .map_err(|e| {
        error!(error=%e, "audit verify query failed");
        Uuid::nil()
    })?;

    let mut expected_prev = vec![0u8; 32];
    for row in rows {
        if row.prev_hash != expected_prev {
            return Err(row.id);
        }
        let body = serde_json::json!({
            "id": row.id,
            "tenant_id": tenant_id,
            "occurred_at": row.occurred_at,
            "actor_kind": row.actor_kind,
            "actor_id": row.actor_id,
            "action": row.action,
            "resource_kind": row.resource_kind,
            "resource_id": row.resource_id,
            "before": row.before,
            "after": row.after,
        });
        let canon = canonical::canonicalize(&body);
        let mut to_hash = canon;
        to_hash.extend_from_slice(&row.prev_hash);
        let computed = hashing::sha256(&to_hash).to_vec();
        if computed != row.row_hash {
            return Err(row.id);
        }
        expected_prev = row.row_hash;
    }
    Ok(())
}

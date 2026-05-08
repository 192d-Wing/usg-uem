//! Policy library — declarative policy documents with versioned, signed bundles.
//!
//! The MVP exposes CRUD on `policies` and `policy_versions`. Bundle signing
//! and signed-URL distribution land in the next milestone; the data path is
//! already in place (`policy_versions.bundle_hash`, `signature`).

use sqlx::PgPool;
use thiserror::Error;
use uuid::Uuid;

use uem_audit_service as audit;
use uem_crypto::{canonical, hashing, Ed25519, SigningError};

#[derive(Debug, Error)]
pub enum PolicyServiceError {
    #[error("not found")]
    NotFound,
    #[error("validation: {0}")]
    Validation(String),
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("signing: {0}")]
    Signing(#[from] SigningError),
    #[error("db: {0}")]
    Db(#[from] sqlx::Error),
}

#[derive(Debug, Clone)]
pub struct CreatePolicyVersionInput {
    pub policy_id: Uuid,
    pub bundle: serde_json::Value,
    pub notes: Option<String>,
}

pub async fn create_version(
    pool: &PgPool,
    signer: Option<&Ed25519>,
    tenant_id: Uuid,
    actor_id: Uuid,
    input: CreatePolicyVersionInput,
) -> Result<i32, PolicyServiceError> {
    let mut tx = pool.begin().await?;

    let row = sqlx::query!(
        r#"SELECT current_version FROM policies WHERE id = $1 AND tenant_id = $2 FOR UPDATE"#,
        input.policy_id,
        tenant_id,
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(PolicyServiceError::NotFound)?;

    let next_version = row.current_version + 1;
    let canon = canonical::canonicalize(&input.bundle);
    let bundle_hash = hashing::sha256(&canon).to_vec();
    let signature = signer.map(|s| s.sign(&bundle_hash).to_vec());

    sqlx::query!(
        r#"
        INSERT INTO policy_versions (
            tenant_id, policy_id, version, bundle, bundle_hash, signature, notes, created_by
        ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)
        "#,
        tenant_id,
        input.policy_id,
        next_version,
        input.bundle,
        bundle_hash,
        signature.as_deref(),
        input.notes,
        actor_id,
    )
    .execute(&mut *tx)
    .await?;

    sqlx::query!(
        r#"UPDATE policies SET current_version = $2 WHERE id = $1"#,
        input.policy_id,
        next_version,
    )
    .execute(&mut *tx)
    .await?;

    audit::write(
        &mut tx,
        audit::AuditWrite {
            tenant_id,
            actor_kind: audit::ActorKind::Admin,
            actor_id: Some(actor_id),
            action: "policy_version.create".into(),
            resource_kind: Some("policy".into()),
            resource_id: Some(input.policy_id),
            client_ip: None,
            user_agent: None,
            before: None,
            after: Some(serde_json::json!({ "version": next_version })),
        },
    )
    .await?;

    tx.commit().await?;
    Ok(next_version)
}

//! Application catalog: applications, versions, packages, and assignments.

use sqlx::PgPool;
use thiserror::Error;
use uuid::Uuid;

use shared_types::api::{
    ApplicationDto, ApplicationVersionDto, AssignmentDto, CreateApplicationRequest,
    CreateApplicationVersionRequest, CreateAssignmentRequest, PackageMetadataDto,
    PackageMetadataRequest,
};
use uem_audit_service as audit;

#[derive(Debug, Error)]
pub enum AppServiceError {
    #[error("not found")]
    NotFound,
    #[error("validation: {0}")]
    Validation(String),
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("db error: {0}")]
    Db(#[from] sqlx::Error),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
}

pub async fn create_application(
    pool: &PgPool,
    tenant_id: Uuid,
    actor_id: Uuid,
    req: CreateApplicationRequest,
) -> Result<ApplicationDto, AppServiceError> {
    if req.name.trim().is_empty() || req.name.len() > 128 {
        return Err(AppServiceError::Validation("name length".into()));
    }
    let mut tx = pool.begin().await?;
    let row = sqlx::query!(
        r#"
        INSERT INTO applications (tenant_id, name, publisher, description, category)
        VALUES ($1,$2,$3,$4,$5)
        RETURNING id, tenant_id, name, publisher, description, category,
                  is_archived, created_at, updated_at
        "#,
        tenant_id,
        req.name,
        req.publisher,
        req.description,
        req.category,
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| match uem_db::map_constraint_err(e) {
        uem_db::DbError::UniqueViolation(m) => AppServiceError::Conflict(m),
        uem_db::DbError::Other(e) => AppServiceError::Db(e),
        other => AppServiceError::Validation(other.to_string()),
    })?;

    audit::write(
        &mut tx,
        audit::AuditWrite {
            tenant_id,
            actor_kind: audit::ActorKind::Admin,
            actor_id: Some(actor_id),
            action: "application.create".into(),
            resource_kind: Some("application".into()),
            resource_id: Some(row.id),
            client_ip: None,
            user_agent: None,
            before: None,
            after: Some(serde_json::json!({ "name": row.name })),
        },
    )
    .await?;

    tx.commit().await?;
    Ok(ApplicationDto {
        id: row.id,
        tenant_id: row.tenant_id,
        name: row.name,
        publisher: row.publisher,
        description: row.description,
        category: row.category,
        is_archived: row.is_archived,
        created_at: row.created_at,
        updated_at: row.updated_at,
    })
}

pub async fn list_applications(
    pool: &PgPool,
    tenant_id: Uuid,
    limit: i64,
) -> Result<Vec<ApplicationDto>, AppServiceError> {
    let rows = sqlx::query!(
        r#"
        SELECT id, tenant_id, name, publisher, description, category,
               is_archived, created_at, updated_at
        FROM applications
        WHERE tenant_id = $1 AND is_archived = false
        ORDER BY name ASC
        LIMIT $2
        "#,
        tenant_id,
        limit,
    )
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| ApplicationDto {
            id: r.id,
            tenant_id: r.tenant_id,
            name: r.name,
            publisher: r.publisher,
            description: r.description,
            category: r.category,
            is_archived: r.is_archived,
            created_at: r.created_at,
            updated_at: r.updated_at,
        })
        .collect())
}

pub async fn get_application(
    pool: &PgPool,
    tenant_id: Uuid,
    id: Uuid,
) -> Result<ApplicationDto, AppServiceError> {
    let row = sqlx::query!(
        r#"
        SELECT id, tenant_id, name, publisher, description, category,
               is_archived, created_at, updated_at
        FROM applications WHERE tenant_id = $1 AND id = $2
        "#,
        tenant_id,
        id,
    )
    .fetch_optional(pool)
    .await?
    .ok_or(AppServiceError::NotFound)?;

    Ok(ApplicationDto {
        id: row.id,
        tenant_id: row.tenant_id,
        name: row.name,
        publisher: row.publisher,
        description: row.description,
        category: row.category,
        is_archived: row.is_archived,
        created_at: row.created_at,
        updated_at: row.updated_at,
    })
}

pub async fn create_version(
    pool: &PgPool,
    tenant_id: Uuid,
    application_id: Uuid,
    req: CreateApplicationVersionRequest,
) -> Result<ApplicationVersionDto, AppServiceError> {
    let row = sqlx::query!(
        r#"
        INSERT INTO application_versions (
            tenant_id, application_id, version, architecture,
            install_command, uninstall_command,
            install_context, install_timeout_secs, restart_behavior, return_codes
        ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
        RETURNING id, application_id, version, architecture, install_command,
                  uninstall_command, install_context, install_timeout_secs,
                  restart_behavior, created_at
        "#,
        tenant_id,
        application_id,
        req.version,
        req.architecture,
        req.install_command,
        req.uninstall_command,
        req.install_context,
        req.install_timeout_secs,
        req.restart_behavior,
        req.return_codes,
    )
    .fetch_one(pool)
    .await
    .map_err(|e| match uem_db::map_constraint_err(e) {
        uem_db::DbError::UniqueViolation(m) => AppServiceError::Conflict(m),
        uem_db::DbError::Other(e) => AppServiceError::Db(e),
        other => AppServiceError::Validation(other.to_string()),
    })?;

    Ok(ApplicationVersionDto {
        id: row.id,
        application_id: row.application_id,
        version: row.version,
        architecture: row.architecture,
        install_command: row.install_command,
        uninstall_command: row.uninstall_command,
        install_context: row.install_context,
        install_timeout_secs: row.install_timeout_secs,
        restart_behavior: row.restart_behavior,
        created_at: row.created_at,
    })
}

pub async fn upsert_package_metadata(
    pool: &PgPool,
    tenant_id: Uuid,
    actor_id: Uuid,
    application_version_id: Uuid,
    req: PackageMetadataRequest,
) -> Result<PackageMetadataDto, AppServiceError> {
    let sha = hex::decode(&req.sha256_hex)
        .map_err(|_| AppServiceError::Validation("sha256_hex must be hex".into()))?;
    if sha.len() != 32 {
        return Err(AppServiceError::Validation("sha256 must be 32 bytes".into()));
    }
    let sig = req
        .signature_hex
        .as_deref()
        .map(|s| hex::decode(s).map_err(|_| AppServiceError::Validation("signature_hex must be hex".into())))
        .transpose()?;

    let mut tx = pool.begin().await?;
    let row = sqlx::query!(
        r#"
        INSERT INTO application_packages (
            tenant_id, application_version_id, object_key, size_bytes,
            sha256, signature, content_type, file_name, uploaded_by
        ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)
        ON CONFLICT (application_version_id) DO UPDATE SET
            object_key = EXCLUDED.object_key,
            size_bytes = EXCLUDED.size_bytes,
            sha256     = EXCLUDED.sha256,
            signature  = EXCLUDED.signature,
            content_type = EXCLUDED.content_type,
            file_name  = EXCLUDED.file_name,
            uploaded_by= EXCLUDED.uploaded_by,
            uploaded_at= now()
        RETURNING id, application_version_id, object_key, size_bytes, sha256,
                  file_name, content_type, uploaded_at
        "#,
        tenant_id,
        application_version_id,
        req.object_key,
        req.size_bytes,
        sha,
        sig,
        req.content_type,
        req.file_name,
        actor_id,
    )
    .fetch_one(&mut *tx)
    .await?;

    audit::write(
        &mut tx,
        audit::AuditWrite {
            tenant_id,
            actor_kind: audit::ActorKind::Admin,
            actor_id: Some(actor_id),
            action: "application_package.upsert".into(),
            resource_kind: Some("application_package".into()),
            resource_id: Some(row.id),
            client_ip: None,
            user_agent: None,
            before: None,
            after: Some(serde_json::json!({
                "application_version_id": application_version_id,
                "object_key": row.object_key,
                "size_bytes": row.size_bytes,
                "sha256_hex": hex::encode(&row.sha256),
            })),
        },
    )
    .await?;

    tx.commit().await?;

    Ok(PackageMetadataDto {
        id: row.id,
        application_version_id: row.application_version_id,
        object_key: row.object_key,
        size_bytes: row.size_bytes,
        sha256_hex: hex::encode(&row.sha256),
        file_name: row.file_name,
        content_type: row.content_type,
        uploaded_at: row.uploaded_at,
    })
}

pub async fn create_assignment(
    pool: &PgPool,
    tenant_id: Uuid,
    actor_id: Uuid,
    req: CreateAssignmentRequest,
) -> Result<AssignmentDto, AppServiceError> {
    let target_count = [req.group_id.is_some(), req.device_id.is_some(), req.user_id.is_some()]
        .iter()
        .filter(|x| **x)
        .count();
    if target_count != 1 {
        return Err(AppServiceError::Validation(
            "exactly one of group_id/device_id/user_id is required".into(),
        ));
    }
    if !matches!(req.intent.as_str(), "required" | "available" | "uninstall") {
        return Err(AppServiceError::Validation("intent must be required|available|uninstall".into()));
    }

    let mut tx = pool.begin().await?;
    let row = sqlx::query!(
        r#"
        INSERT INTO application_assignments (
            tenant_id, application_version_id,
            group_id, device_id, user_id,
            intent, priority, deadline, created_by
        ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)
        RETURNING id, application_version_id, group_id, device_id, user_id,
                  intent, priority, deadline, created_at
        "#,
        tenant_id,
        req.application_version_id,
        req.group_id,
        req.device_id,
        req.user_id,
        req.intent,
        req.priority.unwrap_or(100),
        req.deadline,
        actor_id,
    )
    .fetch_one(&mut *tx)
    .await?;

    audit::write(
        &mut tx,
        audit::AuditWrite {
            tenant_id,
            actor_kind: audit::ActorKind::Admin,
            actor_id: Some(actor_id),
            action: "application_assignment.create".into(),
            resource_kind: Some("application_assignment".into()),
            resource_id: Some(row.id),
            client_ip: None,
            user_agent: None,
            before: None,
            after: Some(serde_json::to_value(AssignmentDto {
                id: row.id,
                application_version_id: row.application_version_id,
                group_id: row.group_id,
                device_id: row.device_id,
                user_id: row.user_id,
                intent: row.intent.clone(),
                priority: row.priority,
                deadline: row.deadline,
                created_at: row.created_at,
            })?),
        },
    )
    .await?;

    tx.commit().await?;

    Ok(AssignmentDto {
        id: row.id,
        application_version_id: row.application_version_id,
        group_id: row.group_id,
        device_id: row.device_id,
        user_id: row.user_id,
        intent: row.intent,
        priority: row.priority,
        deadline: row.deadline,
        created_at: row.created_at,
    })
}

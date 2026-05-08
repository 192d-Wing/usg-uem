//! Check-in handler core: builds the response, persists the check-in, and
//! signs the body. The api-server crate calls into this and returns the
//! resulting `CheckInResponse`.
//!
//! Replay protection: nonces are stored in `device_checkins.nonce` (with a
//! unique partial index per device on the most recent N hours — see
//! migration `0099_replay_unique.sql.todo`). MVP implementation rejects
//! check-ins whose nonce was seen for the same device in the last 24h.

use chrono::{DateTime, Duration, Utc};
use ipnetwork::IpNetwork;
use sqlx::PgPool;
use tracing::warn;
use uuid::Uuid;

use shared_types::checkin::{
    AppAssignment, AppIntent, CdnEndpoint, CheckInRequest, CheckInResponse, DetectionRule,
    InstallContext, InstallSpec, PackageHandle, RestartBehavior, ReturnCodeMapping,
    ReturnCodeResult,
};

use crate::{assignments, DeviceServiceError};

#[derive(Debug, Clone)]
pub struct CheckInConfig {
    pub default_interval_secs: u64,
    pub clock_skew_tolerance_secs: i64,
    pub cdn_base_url: String,
    pub cdn_signed_url_ttl_secs: u64,
}

pub struct CheckInOutcome {
    pub response: CheckInResponse,
    pub canonical_body: Vec<u8>,
}

pub async fn handle_checkin(
    pool: &PgPool,
    cfg: &CheckInConfig,
    device_id: Uuid,
    tenant_id: Uuid,
    client_ip: Option<IpNetwork>,
    req: &CheckInRequest,
) -> Result<CheckInOutcome, DeviceServiceError> {
    if req.device_id != device_id {
        return Err(DeviceServiceError::DeviceNotFound);
    }

    let now: DateTime<Utc> = Utc::now();
    let skew = (now - req.client_timestamp).num_seconds().abs();
    if skew > cfg.clock_skew_tolerance_secs {
        return Err(DeviceServiceError::ClockSkew);
    }

    let nonce_bytes = base64::Engine::decode(
        &base64::engine::general_purpose::STANDARD_NO_PAD,
        req.nonce.trim_end_matches('='),
    )
    .or_else(|_| {
        base64::Engine::decode(
            &base64::engine::general_purpose::STANDARD,
            &req.nonce,
        )
    })
    .map_err(|_| DeviceServiceError::Internal("invalid nonce encoding".into()))?;

    if nonce_bytes.len() < 16 {
        return Err(DeviceServiceError::Internal("nonce too short".into()));
    }

    // Replay check (best-effort, partition-friendly): same device, same nonce within 24h.
    let replay_seen: Option<i64> = sqlx::query_scalar!(
        r#"
        SELECT 1::bigint AS "x?"
        FROM device_checkins
        WHERE device_id = $1
          AND nonce = $2
          AND occurred_at > now() - interval '24 hours'
        LIMIT 1
        "#,
        device_id,
        nonce_bytes
    )
    .fetch_optional(pool)
    .await?
    .flatten();

    if replay_seen.is_some() {
        warn!(%device_id, "replay nonce detected");
        return Err(DeviceServiceError::Internal("nonce replay".into()));
    }

    // Update last_checkin_at + agent/os.
    sqlx::query!(
        r#"
        UPDATE devices
        SET last_checkin_at = $2,
            last_seen_ip = $3,
            agent_version = $4,
            os_build = $5
        WHERE id = $1
        "#,
        device_id,
        now,
        client_ip,
        req.agent_version,
        req.os_build,
    )
    .execute(pool)
    .await?;

    // Insert check-in row.
    sqlx::query!(
        r#"
        INSERT INTO device_checkins (
            tenant_id, device_id, occurred_at, agent_version, os_build, client_ip, nonce
        ) VALUES ($1,$2,$3,$4,$5,$6,$7)
        "#,
        tenant_id,
        device_id,
        now,
        req.agent_version,
        req.os_build,
        client_ip,
        nonce_bytes,
    )
    .execute(pool)
    .await?;

    // Build assignment list.
    let rows = assignments::for_device(pool, device_id).await?;
    let app_assignments: Vec<AppAssignment> = rows
        .into_iter()
        .map(|r| build_app_assignment(cfg, &r))
        .collect();

    // Build remote action queue (state = 'queued'); mark as 'sent'.
    let action_rows = sqlx::query!(
        r#"
        SELECT id, kind, params
        FROM remote_actions
        WHERE device_id = $1 AND state = 'queued'
        ORDER BY queued_at ASC
        FOR UPDATE SKIP LOCKED
        "#,
        device_id
    )
    .fetch_all(pool)
    .await?;

    let action_ids: Vec<Uuid> = action_rows.iter().map(|a| a.id).collect();
    if !action_ids.is_empty() {
        sqlx::query!(
            r#"UPDATE remote_actions SET state='sent', sent_at = now() WHERE id = ANY($1)"#,
            &action_ids,
        )
        .execute(pool)
        .await?;
    }

    let remote_actions = action_rows
        .into_iter()
        .map(|a| shared_types::checkin::RemoteActionItem {
            id: a.id,
            kind: a.kind,
            params: a.params,
        })
        .collect();

    let cdn_endpoints = vec![CdnEndpoint {
        kind: "primary".into(),
        base_url: cfg.cdn_base_url.clone(),
        priority: 100,
    }];

    let mut response = CheckInResponse {
        next_checkin_in_secs: cfg.default_interval_secs,
        policy: None, // TODO(prod): wire policy bundle handle
        app_assignments,
        update_assignments: vec![],
        remote_actions,
        cdn_endpoints,
        server_time: now,
        signature: String::new(),
    };

    let canonical = uem_crypto::canonical::canonicalize(
        &serde_json::to_value(&response).map_err(|e| DeviceServiceError::Internal(e.to_string()))?,
    );
    // signature is filled by caller (api-server holds the signing key).
    response.signature = String::new();

    Ok(CheckInOutcome {
        response,
        canonical_body: canonical,
    })
}

fn build_app_assignment(cfg: &CheckInConfig, r: &assignments::AssignmentRow) -> AppAssignment {
    let url = format!(
        "{}/{}",
        cfg.cdn_base_url.trim_end_matches('/'),
        r.object_key.trim_start_matches('/'),
    );

    let intent = match r.intent.as_str() {
        "available" => AppIntent::Available,
        "uninstall" => AppIntent::Uninstall,
        _ => AppIntent::Required,
    };

    let restart = match r.restart_behavior.as_str() {
        "never" => RestartBehavior::Never,
        "always" => RestartBehavior::Always,
        "soft" => RestartBehavior::Soft,
        "hard" => RestartBehavior::Hard,
        _ => RestartBehavior::IfRequired,
    };

    let return_codes: Vec<ReturnCodeMapping> = serde_json::from_value(r.return_codes.clone())
        .unwrap_or_else(|_| {
            vec![
                ReturnCodeMapping { code: 0, result: ReturnCodeResult::Success },
                ReturnCodeMapping { code: 3010, result: ReturnCodeResult::SoftReboot },
                ReturnCodeMapping { code: 1641, result: ReturnCodeResult::HardReboot },
            ]
        });

    let install_context = match r.install_context.as_str() {
        "user" => InstallContext::User,
        _ => InstallContext::System,
    };

    AppAssignment {
        assignment_id: r.assignment_id,
        application_id: r.application_id,
        application_version_id: r.application_version_id,
        name: r.app_name.clone(),
        version: r.version.clone(),
        intent,
        package: PackageHandle {
            url,
            sha256: hex::encode(&r.sha256),
            size_bytes: r.size_bytes as u64,
            signature: r.signature.as_ref().map(hex::encode),
            file_name: r.file_name.clone(),
            content_type: r.content_type.clone(),
        },
        install: InstallSpec {
            context: install_context,
            command: r.install_command.clone(),
            timeout_secs: r.install_timeout_secs as u32,
        },
        uninstall: r.uninstall_command.as_ref().map(|c| InstallSpec {
            context: install_context,
            command: c.clone(),
            timeout_secs: r.install_timeout_secs as u32,
        }),
        detection: vec![],     // TODO(prod): join + map detection rules
        requirements: vec![],  // TODO(prod): join + map requirement rules
        restart,
        return_codes,
        deadline: r.deadline,
        priority: r.priority,
    }
}

// Silence dead-code warnings for currently-unused detection variants.
#[allow(dead_code)]
fn _detection_kinds() -> &'static [&'static str] {
    &["msi", "file", "registry", "script"]
}

#[allow(dead_code)]
fn _detection_unused(_d: &DetectionRule) {}

/// Persist a status report from the agent.
pub async fn ingest_status(
    pool: &PgPool,
    tenant_id: Uuid,
    device_id: Uuid,
    report: &shared_types::status::StatusReport,
) -> Result<(), DeviceServiceError> {
    let mut tx = pool.begin().await?;

    // Inventory upsert.
    if let Some(inv) = &report.inventory {
        sqlx::query!(
            r#"
            INSERT INTO device_inventory (
                device_id, tenant_id, collected_at,
                tpm_present, secure_boot, bitlocker_state,
                cpu_model, cpu_cores, ram_bytes,
                network_adapters, disks, installed_apps, installed_updates, local_users
            )
            VALUES ($1,$2,now(),$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)
            ON CONFLICT (device_id) DO UPDATE SET
                collected_at = EXCLUDED.collected_at,
                tpm_present = EXCLUDED.tpm_present,
                secure_boot = EXCLUDED.secure_boot,
                bitlocker_state = EXCLUDED.bitlocker_state,
                cpu_model = EXCLUDED.cpu_model,
                cpu_cores = EXCLUDED.cpu_cores,
                ram_bytes = EXCLUDED.ram_bytes,
                network_adapters = EXCLUDED.network_adapters,
                disks = EXCLUDED.disks,
                installed_apps = EXCLUDED.installed_apps,
                installed_updates = EXCLUDED.installed_updates,
                local_users = EXCLUDED.local_users
            "#,
            device_id,
            tenant_id,
            inv.tpm_present,
            inv.secure_boot,
            inv.bitlocker_state,
            inv.cpu_model,
            inv.cpu_cores,
            inv.ram_bytes,
            inv.network_adapters,
            inv.disks,
            inv.installed_apps,
            inv.installed_updates,
            inv.local_users,
        )
        .execute(&mut *tx)
        .await?;
    }

    // Deployment status upsert per assignment.
    for s in &report.deployment_status {
        sqlx::query!(
            r#"
            INSERT INTO deployment_status (
                tenant_id, assignment_id, device_id,
                state, exit_code, started_at, completed_at,
                last_error, logs_ref, attempt, updated_at
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,now())
            ON CONFLICT (assignment_id, device_id) DO UPDATE SET
                state = EXCLUDED.state,
                exit_code = EXCLUDED.exit_code,
                started_at = EXCLUDED.started_at,
                completed_at = EXCLUDED.completed_at,
                last_error = EXCLUDED.last_error,
                logs_ref = EXCLUDED.logs_ref,
                attempt = EXCLUDED.attempt,
                updated_at = now()
            "#,
            tenant_id,
            s.assignment_id,
            device_id,
            format!("{:?}", s.state).to_lowercase(),
            s.exit_code,
            s.started_at,
            s.completed_at,
            s.last_error,
            s.logs_ref,
            s.attempt,
        )
        .execute(&mut *tx)
        .await?;
    }

    if let Some(c) = &report.compliance {
        sqlx::query!(
            r#"UPDATE devices SET compliance_state = $2 WHERE id = $1"#,
            device_id,
            c.overall_state,
        )
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    Ok(())
}

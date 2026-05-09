//! Token-based enrollment flow.
//!
//! 1. Parse `enrollment_token` from request.
//! 2. Look up `enrollment_tokens` row by `token_id`.
//! 3. Verify HMAC of presented secret matches `secret_hash`.
//! 4. Check time window, max_uses, revocation.
//! 5. Within a single tx: increment `used_count`, insert `devices` row,
//!    insert `device_identities` row (cert MVP: server-issued stub PEM),
//!    write audit_event.
//!
//! TODO(prod): replace stub PEM with real CA-issued cert generated from the
//! supplied CSR; see `crypto/ca.rs` placeholder. Add CRL/OCSP integration.

use base64::Engine;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use tracing::{info, warn};
use uuid::Uuid;

use shared_types::enrollment::{EnrollRequest, EnrollResponse};
use uem_audit_service as audit;
use uem_crypto::hmac_token_verify;

use crate::{tokens, DeviceServiceError};

#[derive(Debug, Clone)]
pub struct EnrollmentConfig {
    pub token_pepper: Vec<u8>,
    pub first_checkin_in_secs: u64,
}

pub async fn enroll(
    pool: &PgPool,
    cfg: &EnrollmentConfig,
    req: EnrollRequest,
) -> Result<EnrollResponse, DeviceServiceError> {
    let parsed = tokens::parse(&req.enrollment_token)
        .map_err(|_| DeviceServiceError::InvalidEnrollmentToken)?;

    let mut tx = pool.begin().await?;

    let row = sqlx::query!(
        r#"
        SELECT id, tenant_id, profile_id, secret_hash, max_uses, used_count,
               not_before, expires_at, revoked_at
        FROM enrollment_tokens
        WHERE id = $1
        FOR UPDATE
        "#,
        parsed.token_id,
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(DeviceServiceError::InvalidEnrollmentToken)?;

    if row.revoked_at.is_some() {
        return Err(DeviceServiceError::TokenRevoked);
    }
    let now: DateTime<Utc> = Utc::now();
    if now < row.not_before || now > row.expires_at {
        return Err(DeviceServiceError::TokenExpired);
    }
    if row.used_count >= row.max_uses {
        return Err(DeviceServiceError::TokenExhausted);
    }
    if !hmac_token_verify(&cfg.token_pepper, &parsed.secret, &row.secret_hash) {
        warn!(token_id=%parsed.token_id, "enrollment token secret mismatch");
        return Err(DeviceServiceError::InvalidEnrollmentToken);
    }

    // Resolve naming. Prefer hardware.hostname, else apply naming_template.
    let profile = sqlx::query!(
        r#"SELECT naming_template FROM enrollment_profiles WHERE id = $1"#,
        row.profile_id
    )
    .fetch_one(&mut *tx)
    .await?;

    let hostname = if !req.hardware.hostname.is_empty() {
        req.hardware.hostname.clone()
    } else if let Some(t) = profile.naming_template {
        t.replace(
            "{{serial}}",
            req.hardware.serial.as_deref().unwrap_or("UNKNOWN"),
        )
    } else {
        format!("device-{}", &Uuid::new_v4().simple().to_string()[..8])
    };

    let device_id = Uuid::new_v4();
    sqlx::query!(
        r#"
        INSERT INTO devices (
            id, tenant_id, hostname, serial_number, manufacturer, model,
            os_family, os_version, os_build, architecture, agent_version,
            enrollment_profile_id, compliance_state
        ) VALUES (
            $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,'unknown'
        )
        "#,
        device_id,
        row.tenant_id,
        hostname,
        req.hardware.serial,
        req.hardware.manufacturer,
        req.hardware.model,
        req.platform.os,
        req.platform.build.as_str(),
        req.platform.build,
        req.platform.arch,
        req.agent_version,
        row.profile_id,
    )
    .execute(&mut *tx)
    .await?;

    // Stub device certificate. TODO(prod): issue a real X.509 from internal CA.
    let cert_pem = stub_cert_pem(device_id);
    let thumb = uem_crypto::sha256(cert_pem.as_bytes()).to_vec();
    let not_before = now;
    let not_after = now + chrono::Duration::days(365);

    sqlx::query!(
        r#"
        INSERT INTO device_identities (
            device_id, cert_thumbprint_sha256, cert_pem, not_before, not_after
        ) VALUES ($1,$2,$3,$4,$5)
        "#,
        device_id,
        thumb,
        cert_pem,
        not_before,
        not_after,
    )
    .execute(&mut *tx)
    .await?;

    sqlx::query!(
        r#"UPDATE enrollment_tokens SET used_count = used_count + 1 WHERE id = $1"#,
        row.id,
    )
    .execute(&mut *tx)
    .await?;

    audit::write(
        &mut tx,
        audit::AuditWrite {
            tenant_id: row.tenant_id,
            actor_kind: audit::ActorKind::Device,
            actor_id: Some(device_id),
            action: "device.enroll".into(),
            resource_kind: Some("device".into()),
            resource_id: Some(device_id),
            client_ip: None,
            user_agent: None,
            before: None,
            after: Some(serde_json::json!({
                "hostname": hostname,
                "tenant_id": row.tenant_id,
                "profile_id": row.profile_id,
            })),
        },
    )
    .await?;

    tx.commit().await?;
    info!(%device_id, %hostname, "device enrolled");

    Ok(EnrollResponse {
        device_id,
        tenant_id: row.tenant_id,
        device_cert_pem: cert_pem,
        ca_chain_pem: stub_ca_chain_pem(),
        first_checkin_in_secs: cfg.first_checkin_in_secs,
        issued_at: now,
    })
}

fn stub_cert_pem(device_id: Uuid) -> String {
    // Not a real X.509. Just an identifiable PEM block until the CA module lands.
    let body = base64::engine::general_purpose::STANDARD
        .encode(format!("USG-UEM-DEV-CERT:{device_id}").as_bytes());
    format!("-----BEGIN CERTIFICATE-----\n{body}\n-----END CERTIFICATE-----\n")
}

fn stub_ca_chain_pem() -> String {
    "-----BEGIN CERTIFICATE-----\n# TODO(prod): real internal CA chain\n-----END CERTIFICATE-----\n".to_string()
}

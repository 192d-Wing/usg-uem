//! Enrollment flow:
//!   1. Generate Ed25519 keypair (until the M3 CSR work + real CA lands).
//!   2. Build an `EnrollRequest` with the supplied token and machine info.
//!   3. POST `/api/v1/device/enroll`. On 200, persist the identity bundle
//!      and return the `device_id` to the caller.

use thiserror::Error;
use tracing::{info, warn};

use uem_agent_config::{save as save_config, AgentConfig, EnrollmentState};
use uem_agent_identity as identity;
use uem_agent_wire::{EnrollRequest, EnrollResponse, HardwareInfo, PlatformInfo};

#[derive(Debug, Error)]
pub enum EnrollError {
    #[error("http: {0}")]
    Http(#[from] reqwest::Error),
    #[error("server returned status {0}: {1}")]
    Server(u16, String),
    #[error("identity: {0}")]
    Identity(#[from] identity::IdentityError),
    #[error("config: {0}")]
    Config(#[from] uem_agent_config::ConfigError),
}

pub struct EnrollInputs {
    pub server_base_url: String,
    pub enrollment_token: String,
    pub agent_version: String,
    pub platform: PlatformInfo,
    pub hardware: HardwareInfo,
}

pub async fn enroll(client: &reqwest::Client, inputs: EnrollInputs) -> Result<EnrollResponse, EnrollError> {
    let signing_key = identity::generate_keypair();

    let req = EnrollRequest {
        enrollment_token: inputs.enrollment_token,
        csr_pem: None,
        agent_version: inputs.agent_version,
        platform: inputs.platform,
        hardware: inputs.hardware,
    };

    let url = format!("{}/api/v1/device/enroll", inputs.server_base_url.trim_end_matches('/'));
    info!(%url, "POST /enroll");
    let resp = client.post(&url).json(&req).send().await?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        warn!(status = %status, %body, "enrollment failed");
        return Err(EnrollError::Server(status.as_u16(), body));
    }

    let body: EnrollResponse = resp.json().await?;
    identity::store(&signing_key, &body.device_cert_pem, &body.ca_chain_pem)?;

    let mut cfg = uem_agent_config::load().unwrap_or_default();
    cfg.server_base_url = inputs.server_base_url;
    cfg.enrollment = Some(EnrollmentState {
        device_id: body.device_id,
        tenant_id: body.tenant_id,
        enrolled_at_unix: body.issued_at.timestamp(),
    });
    cfg.checkin.interval_secs = body.first_checkin_in_secs.max(60);
    save_config(&cfg)?;

    info!(device_id = %body.device_id, "enrolled");
    Ok(body)
}

/// Has the agent been enrolled on this host?
pub fn is_enrolled(cfg: &AgentConfig) -> bool {
    cfg.enrollment.is_some() && identity::load().is_ok()
}

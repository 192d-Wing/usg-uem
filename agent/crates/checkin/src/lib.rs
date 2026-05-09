//! Periodic check-in: nonce + timestamp + last-known state, signed
//! response with assignments. Schedule with jitter so a fleet of N
//! agents doesn't stampede the api-server on the hour.
//!
//! TODO(prod): verify the response signature against the server's
//! published Ed25519 public key. The dev backend currently emits
//! "unsigned-dev-mode" as the signature.

use base64::Engine;
use chrono::Utc;
use rand::RngCore;
use thiserror::Error;
use tracing::{info, warn};

use uem_agent_config::AgentConfig;
use uem_agent_wire::{CheckInRequest, CheckInResponse, StatusReport};

#[derive(Debug, Error)]
pub enum CheckinError {
    #[error("http: {0}")]
    Http(#[from] reqwest::Error),
    #[error("server returned status {0}: {1}")]
    Server(u16, String),
    #[error("agent not enrolled")]
    NotEnrolled,
}

pub struct AgentInfo {
    pub agent_version: String,
    pub os_build: String,
}

pub async fn checkin(
    client: &reqwest::Client,
    cfg: &AgentConfig,
    info: &AgentInfo,
) -> Result<CheckInResponse, CheckinError> {
    let device_id = cfg
        .enrollment
        .as_ref()
        .ok_or(CheckinError::NotEnrolled)?
        .device_id;
    let req = CheckInRequest {
        device_id,
        agent_version: info.agent_version.clone(),
        os_build: info.os_build.clone(),
        last_known: None,
        nonce: fresh_nonce_b64(),
        client_timestamp: Utc::now(),
    };

    let url = format!(
        "{}/api/v1/device/checkin",
        cfg.server_base_url.trim_end_matches('/')
    );
    let resp = client
        .post(&url)
        .header("X-Device-Id", device_id.to_string())
        .json(&req)
        .send()
        .await?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        warn!(status = %status, %body, "checkin failed");
        return Err(CheckinError::Server(status.as_u16(), body));
    }
    let body: CheckInResponse = resp.json().await?;
    info!(
        device_id = %device_id,
        next_in_secs = body.next_checkin_in_secs,
        apps = body.app_assignments.len(),
        updates = body.update_assignments.len(),
        "checkin ok"
    );
    Ok(body)
}

pub async fn report_status(
    client: &reqwest::Client,
    cfg: &AgentConfig,
    report: &StatusReport,
) -> Result<(), CheckinError> {
    let device_id = cfg
        .enrollment
        .as_ref()
        .ok_or(CheckinError::NotEnrolled)?
        .device_id;
    let url = format!(
        "{}/api/v1/device/status",
        cfg.server_base_url.trim_end_matches('/')
    );
    let resp = client
        .post(&url)
        .header("X-Device-Id", device_id.to_string())
        .json(report)
        .send()
        .await?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        warn!(status = %status, %body, "status post failed");
        return Err(CheckinError::Server(status.as_u16(), body));
    }
    Ok(())
}

/// Pure helper: returns a base64-encoded 32-byte random nonce.
pub fn fresh_nonce_b64() -> String {
    let mut buf = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut buf);
    base64::engine::general_purpose::STANDARD.encode(buf)
}

/// Compute the next sleep interval given an interval in seconds and a
/// jitter percentage in `[0, 100)`. Always returns at least 1s.
pub fn jittered_interval(interval_secs: u64, jitter_pct: u8) -> std::time::Duration {
    if interval_secs == 0 {
        return std::time::Duration::from_secs(1);
    }
    let span = (interval_secs as f64) * (jitter_pct.min(99) as f64) / 100.0;
    let offset: f64 = rand::random::<f64>() * span * 2.0 - span;
    let secs = ((interval_secs as f64) + offset).max(1.0) as u64;
    std::time::Duration::from_secs(secs)
}

/// Stable client identity for outbound HTTP. Wraps reqwest defaults with
/// our agent UA so the backend's logs stay grep-able.
pub fn build_http_client(agent_version: &str) -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(format!("usg-uem-agent/{agent_version}"))
        .build()
        .expect("reqwest client build")
}

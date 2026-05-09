//! Declarative policy apply. MVP: a NoOp engine that records the bundle
//! version it last applied, so the next check-in's `last_known.policy_version`
//! is honest. Real CIS / STIG / Microsoft Security Baseline application
//! lands when the engine + per-setting actuators are written.
//!
//! TODO(prod): fetch + verify policy bundle (Ed25519 signature over RFC 8785
//! canonical JSON), parse `PolicyKind`-tagged actions, drive a per-action
//! actuator (registry, scheduled-task, BitLocker, firewall, etc.), and on
//! failure roll back to the last-known-good bundle.

use thiserror::Error;
use tracing::info;

use uem_agent_wire::PolicyHandle;

#[derive(Debug, Error)]
pub enum PolicyError {
    #[error("verify: {0}")]
    Verify(#[from] uem_agent_crypto::CryptoError),
    #[error("not implemented")]
    NotImplemented,
}

#[derive(Debug, Clone)]
pub struct ApplyOutcome {
    pub applied_version: i32,
    pub findings: Vec<String>,
}

pub fn apply_noop(handle: &PolicyHandle) -> Result<ApplyOutcome, PolicyError> {
    info!(version = handle.version, hash = %handle.sha256, "policy apply (noop)");
    Ok(ApplyOutcome { applied_version: handle.version, findings: vec![] })
}

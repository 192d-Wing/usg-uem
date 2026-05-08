//! ABAC overlay (stub).
//!
//! Production: load an OPA Rego bundle at process start; on each authorized
//! admin request, evaluate `data.uem.allow` with input attributes:
//!   * subject: { id, tenant, roles, mfa_amr, ... }
//!   * action:  permission code
//!   * resource: { kind, id, tenant, classification, owner, ... }
//!   * env:     { time, source_ip, ip_zone, mfa_strength, ... }
//! When ABAC denies, the API returns 403 even if RBAC would allow.
//!
//! MVP: this stub always returns Allow. The integration point sits in the
//! permission middleware so production turn-on is a single config flip.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum AbacDecision {
    Allow,
    Deny,
}

#[derive(Debug, Clone)]
pub struct AbacInput<'a> {
    pub permission: &'a str,
    pub resource_kind: Option<&'a str>,
}

pub fn evaluate(_input: &AbacInput<'_>) -> AbacDecision {
    AbacDecision::Allow
}

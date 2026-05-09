//! Compliance evaluator.
//!
//! TODO(prod): evaluate `compliance_policies` against the local registry +
//! WMI + filesystem state, returning per-policy pass/fail records that
//! the backend rolls up to a tenant-wide compliance dashboard. MVP returns
//! a benign "compliant" snapshot so the wire path round-trips.

use uem_agent_wire::ComplianceSnapshot;

pub fn evaluate() -> ComplianceSnapshot {
    ComplianceSnapshot {
        overall_state: "compliant".into(),
        findings: serde_json::json!([]),
    }
}

//! Windows Update orchestration.
//!
//! TODO(prod): drive the Windows Update Agent COM API (IUpdateSession +
//! IUpdateSearcher + IUpdateInstaller), gated by ring assignments from the
//! backend. For MVP this is a stub that returns "no work" so the check-in
//! loop has something to call.

use uem_agent_wire::{UpdateAssignment, UpdateStatusItem};

pub fn scan_and_report(_assignments: &[UpdateAssignment]) -> Vec<UpdateStatusItem> {
    vec![]
}

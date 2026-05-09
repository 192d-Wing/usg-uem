//! `collect_diagnostics` remote-action implementation.
//!
//! TODO(prod): on receipt of a `RemoteActionKind::CollectDiagnostics`,
//! gather the recent agent log file, the local config (with secrets
//! scrubbed), the SQLite queue file, and the last 24h of Windows
//! event-log entries from System/Application/Setup, package as a tar.zst,
//! upload via presigned PUT, and surface the URL on the action result.

#[derive(Debug, Default)]
pub struct DiagnosticsBundle {
    pub size_bytes: u64,
    pub note: String,
}

pub fn collect_stub() -> DiagnosticsBundle {
    DiagnosticsBundle {
        size_bytes: 0,
        note: "diagnostics collection is stubbed in MVP".into(),
    }
}

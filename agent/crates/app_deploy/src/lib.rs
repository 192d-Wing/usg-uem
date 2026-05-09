//! Apply an `AppAssignment` end-to-end:
//!   detection → download → SHA-256 verify → install → status.
//!
//! For MVP the install command runs as the LocalSystem context the agent
//! runs under; the `InstallContext::User` arm is stubbed (TODO(prod):
//! impersonate the active interactive token via WTSQueryUserToken).
//!
//! Detection rules are stub — we always assume "not installed" so the
//! deploy path runs. Real WMI / registry / file-presence detection lands
//! with the `inventory` crate.

use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::Utc;
use thiserror::Error;
use tokio::process::Command;
use tracing::info;

use uem_agent_config::config_dir;
use uem_agent_downloader as downloader;
use uem_agent_wire::{
    AppAssignment, AppIntent, DeploymentState, DeploymentStatusItem, ReturnCodeMapping,
    ReturnCodeResult,
};

#[derive(Debug, Error)]
pub enum DeployError {
    #[error("download: {0}")]
    Download(#[from] downloader::DownloadError),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("install timed out after {0:?}")]
    Timeout(Duration),
    #[error("process spawn failed: {0}")]
    Spawn(String),
}

pub fn cache_dir() -> PathBuf {
    config_dir().join("cache").join("apps")
}

pub async fn apply(
    client: &reqwest::Client,
    asg: &AppAssignment,
) -> Result<DeploymentStatusItem, DeployError> {
    let started_at = Utc::now();
    info!(
        assignment_id = %asg.assignment_id,
        name = %asg.name,
        version = %asg.version,
        intent = ?asg.intent,
        "apply"
    );

    if asg.intent == AppIntent::Available {
        return Ok(skip(asg, started_at, "available intent — no-op in MVP"));
    }

    let file_name = asg
        .package
        .file_name
        .clone()
        .unwrap_or_else(|| format!("{}-{}.bin", asg.application_id, asg.application_version_id));
    let dest = cache_dir()
        .join(asg.application_version_id.to_string())
        .join(file_name);

    let _dl = downloader::fetch_verified(client, &asg.package.url, &dest, &asg.package.sha256).await?;

    let spec = if asg.intent == AppIntent::Uninstall {
        match &asg.uninstall {
            Some(u) => u,
            None => {
                return Ok(skip(asg, started_at, "uninstall requested but no uninstall spec"));
            }
        }
    } else {
        &asg.install
    };

    let result = run_command(
        &spec.command,
        &dest,
        Duration::from_secs(spec.timeout_secs.max(1) as u64),
    )
    .await?;
    let mapped = classify_exit(result.exit_code, &asg.return_codes);

    Ok(DeploymentStatusItem {
        assignment_id: asg.assignment_id,
        state: state_from(mapped, asg.intent),
        exit_code: Some(result.exit_code),
        started_at: Some(started_at),
        completed_at: Some(Utc::now()),
        last_error: result.stderr_tail,
        logs_ref: None,
        attempt: 1,
    })
}

fn skip(
    asg: &AppAssignment,
    started_at: chrono::DateTime<Utc>,
    reason: &str,
) -> DeploymentStatusItem {
    DeploymentStatusItem {
        assignment_id: asg.assignment_id,
        state: DeploymentState::Pending,
        exit_code: None,
        started_at: Some(started_at),
        completed_at: Some(Utc::now()),
        last_error: Some(reason.to_string()),
        logs_ref: None,
        attempt: 1,
    }
}

struct CommandResult {
    exit_code: i32,
    stderr_tail: Option<String>,
}

async fn run_command(
    template: &str,
    package_path: &Path,
    timeout: Duration,
) -> Result<CommandResult, DeployError> {
    // The first token of the install template is treated as the binary
    // (resolved relative to the cached download dir if not absolute).
    // Remaining tokens are arguments.
    let mut tokens = template.split_whitespace();
    let head = tokens.next().unwrap_or("");
    let args: Vec<String> = tokens.map(|s| s.to_string()).collect();

    let resolved = if head.starts_with('"') || Path::new(head).is_absolute() {
        PathBuf::from(head.trim_matches('"'))
    } else if let Some(dir) = package_path.parent() {
        dir.join(head)
    } else {
        PathBuf::from(head)
    };
    info!(cmd = %resolved.display(), ?args, "exec");

    let mut cmd = Command::new(&resolved);
    cmd.args(&args);
    if let Some(parent) = package_path.parent() {
        cmd.current_dir(parent);
    }

    let output_fut = cmd.output();
    let output = tokio::time::timeout(timeout, output_fut)
        .await
        .map_err(|_| DeployError::Timeout(timeout))?
        .map_err(|e| DeployError::Spawn(e.to_string()))?;
    let code = output.status.code().unwrap_or(-1);
    let tail = if !output.stderr.is_empty() {
        let s = String::from_utf8_lossy(&output.stderr);
        let n = s.len().saturating_sub(512);
        Some(s[n..].to_string())
    } else {
        None
    };
    Ok(CommandResult { exit_code: code, stderr_tail: tail })
}

fn classify_exit(code: i32, mapping: &[ReturnCodeMapping]) -> ReturnCodeResult {
    for m in mapping {
        if m.code == code {
            return m.result;
        }
    }
    if code == 0 {
        ReturnCodeResult::Success
    } else {
        ReturnCodeResult::Failure
    }
}

fn state_from(r: ReturnCodeResult, intent: AppIntent) -> DeploymentState {
    match (r, intent) {
        (ReturnCodeResult::Success, AppIntent::Uninstall)
        | (ReturnCodeResult::SoftReboot, AppIntent::Uninstall)
        | (ReturnCodeResult::HardReboot, AppIntent::Uninstall) => DeploymentState::Uninstalled,
        (ReturnCodeResult::Success, _)
        | (ReturnCodeResult::SoftReboot, _)
        | (ReturnCodeResult::HardReboot, _) => DeploymentState::Installed,
        (ReturnCodeResult::Failure, _) | (ReturnCodeResult::Retry, _) => DeploymentState::Failed,
    }
}

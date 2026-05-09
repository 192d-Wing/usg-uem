//! USG-UEM agent entrypoint.
//!
//! Three subcommands for the MVP:
//!   * `enroll --token <T>`        — runs the one-time enrollment.
//!   * `checkin-once`              — single check-in cycle, useful for tests.
//!   * `run`                       — long-lived loop with jittered schedule.
//!
//! The Windows-service shim (panic-safe logging, SCM control codes) is
//! TODO(prod) — for MVP `run` is just a console process. Service install
//! will wrap this binary via `sc.exe` or `New-Service` once the panic-safe
//! shim lands.

use anyhow::{Context, Result};
use chrono::Utc;
use clap::{Parser, Subcommand};
use tracing::{error, info, warn};

use uem_agent_app_deploy as app_deploy;
use uem_agent_checkin as checkin;
use uem_agent_command_queue::Queue;
use uem_agent_compliance as compliance;
use uem_agent_config as config;
use uem_agent_enrollment as enrollment;
use uem_agent_inventory as inventory;
use uem_agent_policy as policy;
use uem_agent_update_manager as update_manager;
use uem_agent_wire::StatusReport;

const AGENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Parser)]
#[command(name = "uem-agent")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    Enroll {
        #[arg(long)]
        server: String,
        #[arg(long)]
        token: String,
    },
    CheckinOnce,
    Run,
}

#[tokio::main]
async fn main() -> Result<()> {
    uem_agent_logging::init()?;
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Enroll { server, token } => cmd_enroll(server, token).await,
        Cmd::CheckinOnce => cmd_checkin_once().await,
        Cmd::Run => cmd_run().await,
    }
}

async fn cmd_enroll(server: String, token: String) -> Result<()> {
    let client = checkin::build_http_client(AGENT_VERSION);
    let plat = inventory::collect_platform();
    let hw = inventory::collect_hardware();
    let resp = enrollment::enroll(
        &client,
        enrollment::EnrollInputs {
            server_base_url: server,
            enrollment_token: token,
            agent_version: AGENT_VERSION.into(),
            platform: plat,
            hardware: hw,
        },
    )
    .await
    .context("enroll")?;
    println!("enrolled: device_id={} tenant_id={}", resp.device_id, resp.tenant_id);
    Ok(())
}

async fn cmd_checkin_once() -> Result<()> {
    let cfg = config::load().context("load config")?;
    if !enrollment::is_enrolled(&cfg) {
        anyhow::bail!("agent is not enrolled — run `uem-agent enroll --server <URL> --token <T>`");
    }

    let client = checkin::build_http_client(AGENT_VERSION);
    run_one_cycle(&client, &cfg).await
}

async fn cmd_run() -> Result<()> {
    let cfg = config::load().context("load config")?;
    if !enrollment::is_enrolled(&cfg) {
        anyhow::bail!("agent is not enrolled — run `uem-agent enroll --server <URL> --token <T>`");
    }
    let client = checkin::build_http_client(AGENT_VERSION);

    loop {
        if let Err(e) = run_one_cycle(&client, &cfg).await {
            error!(error = %e, "cycle failed");
        }
        let cfg = config::load().unwrap_or(cfg.clone());
        let sleep = checkin::jittered_interval(cfg.checkin.interval_secs, cfg.checkin.jitter_pct);
        info!(?sleep, "next checkin scheduled");
        tokio::time::sleep(sleep).await;
    }
}

async fn run_one_cycle(client: &reqwest::Client, cfg: &config::AgentConfig) -> Result<()> {
    let info = checkin::AgentInfo {
        agent_version: AGENT_VERSION.into(),
        os_build: inventory::collect_platform().build,
    };
    let resp = checkin::checkin(client, cfg, &info).await?;

    if let Some(handle) = &resp.policy {
        if let Err(e) = policy::apply_noop(handle) {
            warn!(error = %e, "policy apply failed");
        }
    }

    let mut deployment_status = Vec::new();
    for asg in &resp.app_assignments {
        match app_deploy::apply(client, asg).await {
            Ok(item) => deployment_status.push(item),
            Err(e) => {
                error!(assignment = %asg.assignment_id, error = %e, "deploy failed");
                deployment_status.push(uem_agent_wire::DeploymentStatusItem {
                    assignment_id: asg.assignment_id,
                    state: uem_agent_wire::DeploymentState::Failed,
                    exit_code: None,
                    started_at: Some(Utc::now()),
                    completed_at: Some(Utc::now()),
                    last_error: Some(e.to_string()),
                    logs_ref: None,
                    attempt: 1,
                });
            }
        }
    }
    let update_status = update_manager::scan_and_report(&resp.update_assignments);

    let report = StatusReport {
        device_id: cfg.enrollment.as_ref().expect("enrolled").device_id,
        agent_version: AGENT_VERSION.into(),
        reported_at: Utc::now(),
        deployment_status: deployment_status.clone(),
        update_status,
        inventory: Some(inventory::collect()),
        compliance: Some(compliance::evaluate()),
    };

    if let Err(e) = checkin::report_status(client, cfg, &report).await {
        warn!(error = %e, "status post failed; enqueuing");
        if let Ok(q) = Queue::open() {
            for item in &deployment_status {
                let _ = q.enqueue_status(item);
            }
        }
    }

    Ok(())
}

//! Versioned on-disk agent config.
//!
//! Layout:
//!   %ProgramData%\USG-UEM\config.json   (Windows)
//!   /etc/usg-uem/config.json            (Linux, dev)
//!   $UEM_AGENT_CONFIG_DIR overrides     (tests + dev)
//!
//! Schema is versioned; loads of an older `version` go through
//! `migrate_in_place` so newly-added fields take their defaults.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

pub const CURRENT_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("parse: {0}")]
    Parse(#[from] serde_json::Error),
    #[error("config schema version {found} is newer than {supported}")]
    SchemaTooNew { found: u32, supported: u32 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentConfig {
    pub schema_version: u32,
    pub server_base_url: String,
    pub enrollment: Option<EnrollmentState>,
    pub checkin: CheckinSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnrollmentState {
    pub device_id: Uuid,
    pub tenant_id: Uuid,
    pub enrolled_at_unix: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckinSettings {
    pub interval_secs: u64,
    pub jitter_pct: u8,
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            server_base_url: "http://localhost:8080".into(),
            enrollment: None,
            checkin: CheckinSettings { interval_secs: 3600, jitter_pct: 20 },
        }
    }
}

pub fn config_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("UEM_AGENT_CONFIG_DIR") {
        return PathBuf::from(custom);
    }
    #[cfg(windows)]
    {
        let pd = std::env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".into());
        PathBuf::from(pd).join("USG-UEM")
    }
    #[cfg(not(windows))]
    {
        PathBuf::from("/etc/usg-uem")
    }
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn load() -> Result<AgentConfig, ConfigError> {
    let path = config_path();
    if !path.exists() {
        return Ok(AgentConfig::default());
    }
    let bytes = std::fs::read(&path)?;
    let mut cfg: AgentConfig = serde_json::from_slice(&bytes)?;
    if cfg.schema_version > CURRENT_SCHEMA_VERSION {
        return Err(ConfigError::SchemaTooNew {
            found: cfg.schema_version,
            supported: CURRENT_SCHEMA_VERSION,
        });
    }
    migrate_in_place(&mut cfg);
    Ok(cfg)
}

pub fn save(cfg: &AgentConfig) -> Result<(), ConfigError> {
    let dir = config_dir();
    std::fs::create_dir_all(&dir)?;
    write_atomic(&dir.join("config.json"), &serde_json::to_vec_pretty(cfg)?)?;
    Ok(())
}

fn migrate_in_place(cfg: &mut AgentConfig) {
    cfg.schema_version = CURRENT_SCHEMA_VERSION;
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(tmp, path)?;
    Ok(())
}

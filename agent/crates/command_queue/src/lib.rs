//! Local SQLite queue for outbound work the agent owes the backend
//! (deployment status, update status, remote-action results). On a
//! flaky / offline link we keep enqueuing locally and drain on reconnect.
//!
//! For MVP we expose `enqueue_status` + `drain_status` only. Retry
//! policy + dead-letter handling lands when the agent grows a real
//! supervisor (post-M3).

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use rusqlite::{params, Connection};
use thiserror::Error;
use uuid::Uuid;

use uem_agent_config::config_dir;
use uem_agent_wire::DeploymentStatusItem;

#[derive(Debug, Error)]
pub enum QueueError {
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("parse: {0}")]
    Parse(#[from] serde_json::Error),
}

pub struct Queue {
    conn: Connection,
}

fn db_path() -> PathBuf {
    config_dir().join("queue.sqlite")
}

impl Queue {
    pub fn open() -> Result<Self, QueueError> {
        let dir = config_dir();
        std::fs::create_dir_all(&dir)?;
        let conn = Connection::open(db_path())?;
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS status_queue (
                id TEXT PRIMARY KEY,
                payload TEXT NOT NULL,
                enqueued_at TEXT NOT NULL,
                attempts INTEGER NOT NULL DEFAULT 0
            );
            "#,
        )?;
        Ok(Self { conn })
    }

    pub fn enqueue_status(&self, item: &DeploymentStatusItem) -> Result<(), QueueError> {
        let id = Uuid::new_v4().to_string();
        let payload = serde_json::to_string(item)?;
        let now: DateTime<Utc> = Utc::now();
        self.conn.execute(
            "INSERT INTO status_queue (id, payload, enqueued_at) VALUES (?,?,?)",
            params![id, payload, now.to_rfc3339()],
        )?;
        Ok(())
    }

    pub fn drain_status(&self, max: usize) -> Result<Vec<(String, DeploymentStatusItem)>, QueueError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, payload FROM status_queue ORDER BY enqueued_at ASC LIMIT ?")?;
        let rows = stmt
            .query_map(params![max as i64], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        let mut out = Vec::new();
        for r in rows {
            let (id, payload) = r?;
            let item: DeploymentStatusItem = serde_json::from_str(&payload)?;
            out.push((id, item));
        }
        Ok(out)
    }

    pub fn ack(&self, id: &str) -> Result<(), QueueError> {
        self.conn
            .execute("DELETE FROM status_queue WHERE id = ?", params![id])?;
        Ok(())
    }

    pub fn pending(&self) -> Result<i64, QueueError> {
        let n: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM status_queue", [], |r| r.get(0))?;
        Ok(n)
    }
}

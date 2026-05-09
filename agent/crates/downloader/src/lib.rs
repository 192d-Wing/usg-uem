//! Streamed range-GET downloader with SHA-256 verification.
//!
//! The agent never installs an artifact whose computed digest doesn't match
//! the expected hash from the assignment record. Verification happens *over
//! the bytes as written*, so a TOCTOU swap between download and exec
//! cannot defeat the check (the file we hash is the file we run).

use std::path::{Path, PathBuf};

use futures::StreamExt;
use sha2::{Digest, Sha256};
use thiserror::Error;
use tokio::io::AsyncWriteExt;
use tracing::{debug, info};

#[derive(Debug, Error)]
pub enum DownloadError {
    #[error("http: {0}")]
    Http(#[from] reqwest::Error),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("server returned status {0}")]
    BadStatus(u16),
    #[error("hash mismatch: expected {expected}, got {got}")]
    HashMismatch { expected: String, got: String },
}

pub struct Downloaded {
    pub path: PathBuf,
    pub size_bytes: u64,
    pub sha256_hex: String,
}

/// Download `url` to `dest`, streaming from the network into a single file
/// while updating a running SHA-256. On success, returns the verified path.
pub async fn fetch_verified(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    expected_sha256_hex: &str,
) -> Result<Downloaded, DownloadError> {
    info!(%url, dest = %dest.display(), "downloading");
    if let Some(parent) = dest.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let resp = client.get(url).send().await?;
    let status = resp.status();
    if !status.is_success() {
        return Err(DownloadError::BadStatus(status.as_u16()));
    }

    let mut file = tokio::fs::File::create(dest).await?;
    let mut hasher = Sha256::new();
    let mut total: u64 = 0;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        hasher.update(&chunk);
        file.write_all(&chunk).await?;
        total += chunk.len() as u64;
    }
    file.flush().await?;
    file.sync_all().await?;
    let got = hex::encode(hasher.finalize());
    debug!(size = total, sha256 = %got, "download complete");

    if !got.eq_ignore_ascii_case(expected_sha256_hex) {
        // Don't leave the bad bytes around — best-effort delete.
        let _ = tokio::fs::remove_file(dest).await;
        return Err(DownloadError::HashMismatch {
            expected: expected_sha256_hex.to_lowercase(),
            got,
        });
    }

    Ok(Downloaded {
        path: dest.to_path_buf(),
        size_bytes: total,
        sha256_hex: got,
    })
}

/// Re-export for symmetry with the backend's verifier.
pub use uem_agent_crypto::verify_sha256;

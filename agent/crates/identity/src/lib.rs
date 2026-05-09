//! Per-device identity: a long-term Ed25519 keypair plus the X.509 cert
//! and CA chain returned by enrollment.
//!
//! Storage layout (`%ProgramData%\USG-UEM\identity.json` on Windows,
//! `/etc/usg-uem/identity.json` elsewhere):
//!   {
//!     "kind": "ed25519",
//!     "private_key_blob": "<bytes>",     // see "Wrapping" below
//!     "public_key": "<32-byte raw>",
//!     "device_cert_pem": "...",
//!     "ca_chain_pem": "..."
//!   }
//!
//! Wrapping:
//!   MVP — plain bytes on disk with restrictive directory perms.
//!   TODO(prod) — wrap with DPAPI(CRYPTPROTECT_LOCAL_MACHINE) on Windows
//!   and libsecret/keyctl on Linux. The schema is forward-compatible:
//!   `kind = "ed25519+dpapi"` will identify wrapped blobs.

use std::path::PathBuf;

use ed25519_dalek::SigningKey;
use rand::rngs::OsRng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use uem_agent_config::config_dir;

#[derive(Debug, Error)]
pub enum IdentityError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("parse: {0}")]
    Parse(#[from] serde_json::Error),
    #[error("identity not present")]
    NotFound,
    #[error("identity blob is malformed")]
    Malformed,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct IdentityFile {
    pub kind: String,
    pub private_key_blob: Vec<u8>,
    pub public_key: Vec<u8>,
    pub device_cert_pem: String,
    pub ca_chain_pem: String,
}

#[derive(Debug)]
pub struct Identity {
    pub signing_key: SigningKey,
    pub device_cert_pem: String,
    pub ca_chain_pem: String,
}

impl Identity {
    pub fn cert_thumbprint_sha256(&self) -> [u8; 32] {
        let mut h = Sha256::new();
        h.update(self.device_cert_pem.as_bytes());
        h.finalize().into()
    }
    pub fn cert_thumbprint_hex(&self) -> String {
        hex::encode(self.cert_thumbprint_sha256())
    }
}

fn identity_path() -> PathBuf {
    config_dir().join("identity.json")
}

pub fn generate_keypair() -> SigningKey {
    SigningKey::generate(&mut OsRng)
}

pub fn store(
    signing_key: &SigningKey,
    device_cert_pem: &str,
    ca_chain_pem: &str,
) -> Result<(), IdentityError> {
    let dir = config_dir();
    std::fs::create_dir_all(&dir)?;

    let f = IdentityFile {
        kind: "ed25519".into(),
        private_key_blob: signing_key.to_bytes().to_vec(),
        public_key: signing_key.verifying_key().to_bytes().to_vec(),
        device_cert_pem: device_cert_pem.to_string(),
        ca_chain_pem: ca_chain_pem.to_string(),
    };
    let bytes = serde_json::to_vec_pretty(&f)?;
    let path = identity_path();
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, &bytes)?;
    std::fs::rename(tmp, path)?;
    Ok(())
}

pub fn load() -> Result<Identity, IdentityError> {
    let path = identity_path();
    if !path.exists() {
        return Err(IdentityError::NotFound);
    }
    let f: IdentityFile = serde_json::from_slice(&std::fs::read(path)?)?;
    let arr: [u8; 32] = f
        .private_key_blob
        .as_slice()
        .try_into()
        .map_err(|_| IdentityError::Malformed)?;
    let signing_key = SigningKey::from_bytes(&arr);
    Ok(Identity {
        signing_key,
        device_cert_pem: f.device_cert_pem,
        ca_chain_pem: f.ca_chain_pem,
    })
}

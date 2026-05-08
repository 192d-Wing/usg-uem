//! Secrets resolver abstraction.
//!
//! Production implementations: HashiCorp Vault, AWS Secrets Manager, Azure
//! Key Vault. The `EnvSecrets` adapter is fine for local dev only.

use async_trait::async_trait;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SecretsError {
    #[error("secret not found: {0}")]
    NotFound(String),
    #[error("secrets backend error: {0}")]
    Backend(String),
}

#[async_trait]
pub trait SecretsBackend: Send + Sync {
    async fn get(&self, name: &str) -> Result<String, SecretsError>;
}

pub struct EnvSecrets;

#[async_trait]
impl SecretsBackend for EnvSecrets {
    async fn get(&self, name: &str) -> Result<String, SecretsError> {
        std::env::var(name).map_err(|_| SecretsError::NotFound(name.to_string()))
    }
}

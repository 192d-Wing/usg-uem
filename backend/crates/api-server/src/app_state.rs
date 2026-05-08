//! Top-level application state shared by all axum handlers.

use std::sync::Arc;

use anyhow::Result;
use axum::extract::FromRef;
use sqlx::PgPool;

use uem_auth::{
    admin::{AdminAuthConfig, AdminAuthState},
    device::{DeviceAuthConfig, DeviceAuthState},
};
use uem_crypto::Ed25519;

use crate::config::AppConfig;

#[derive(Clone)]
pub struct AppState {
    pub cfg: Arc<AppConfig>,
    pub pool: PgPool,
    pub signer: Option<Arc<Ed25519>>,
    pub admin_auth: AdminAuthState,
    pub device_auth: DeviceAuthState,
}

impl AppState {
    pub async fn build(cfg: AppConfig, pool: PgPool) -> Result<Self> {
        let signer = match cfg.policy_signing_key {
            Some(seed) => Some(Arc::new(Ed25519::from_seed_bytes(&seed)?)),
            None => None,
        };

        let admin_auth = AdminAuthState {
            pool: pool.clone(),
            cfg: AdminAuthConfig {
                allow_dev_header: cfg.allow_dev_headers,
            },
        };
        let device_auth = DeviceAuthState {
            pool: pool.clone(),
            cfg: DeviceAuthConfig {
                allow_dev_header: cfg.allow_dev_headers,
                require_mtls: cfg.require_mtls,
            },
        };

        Ok(Self {
            cfg: Arc::new(cfg),
            pool,
            signer,
            admin_auth,
            device_auth,
        })
    }
}

impl FromRef<AppState> for AdminAuthState {
    fn from_ref(input: &AppState) -> Self {
        input.admin_auth.clone()
    }
}

impl FromRef<AppState> for DeviceAuthState {
    fn from_ref(input: &AppState) -> Self {
        input.device_auth.clone()
    }
}

impl FromRef<AppState> for PgPool {
    fn from_ref(input: &AppState) -> Self {
        input.pool.clone()
    }
}

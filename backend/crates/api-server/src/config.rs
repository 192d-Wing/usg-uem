use anyhow::{anyhow, Result};
use base64::Engine;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub app_env: String,
    pub bind_addr: String,
    pub public_base_url: String,

    pub database_url: String,
    pub database_max_connections: u32,

    pub redis_url: Option<String>,

    pub cdn_base_url: String,
    pub cdn_signed_url_ttl: Duration,

    pub object_store_endpoint: String,
    pub object_store_region: String,
    pub object_store_bucket: String,
    pub object_store_access_key: String,
    pub object_store_secret_key: String,
    pub object_store_force_path_style: bool,

    pub policy_signing_key: Option<[u8; 32]>,
    pub enrollment_token_pepper: Vec<u8>,

    pub require_mtls: bool,
    pub allow_dev_headers: bool,

    pub default_checkin_interval: Duration,
    pub clock_skew_tolerance: Duration,
    pub first_checkin_interval: Duration,
}

impl AppConfig {
    pub fn from_env() -> Result<Self> {
        let app_env = std::env::var("APP_ENV").unwrap_or_else(|_| "development".into());
        let bind_addr = std::env::var("API_BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".into());
        let public_base_url = std::env::var("API_PUBLIC_BASE_URL")
            .unwrap_or_else(|_| "http://localhost:8080".into());
        let database_url = std::env::var("DATABASE_URL")
            .unwrap_or_else(|_| "postgres://uem:uem@localhost:5432/uem".into());
        let database_max_connections = std::env::var("DATABASE_MAX_CONNECTIONS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(20);
        let redis_url = std::env::var("REDIS_URL").ok();

        let cdn_base_url = std::env::var("CDN_BASE_URL")
            .unwrap_or_else(|_| "http://localhost:9000/uem-packages".into());
        let cdn_signed_url_ttl_secs = std::env::var("CDN_SIGNED_URL_TTL_SECS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(600);

        let object_store_endpoint = std::env::var("OBJECT_STORE_ENDPOINT")
            .unwrap_or_else(|_| "http://localhost:9000".into());
        let object_store_region = std::env::var("OBJECT_STORE_REGION")
            .unwrap_or_else(|_| "us-gov-west-1".into());
        let object_store_bucket = std::env::var("OBJECT_STORE_BUCKET")
            .unwrap_or_else(|_| "uem-packages".into());
        let object_store_access_key =
            std::env::var("OBJECT_STORE_ACCESS_KEY").unwrap_or_else(|_| "minioadmin".into());
        let object_store_secret_key =
            std::env::var("OBJECT_STORE_SECRET_KEY").unwrap_or_else(|_| "minioadmin".into());
        let object_store_force_path_style = std::env::var("OBJECT_STORE_FORCE_PATH_STYLE")
            .map(|s| s == "true" || s == "1")
            .unwrap_or(true);

        let policy_signing_key = match std::env::var("POLICY_SIGNING_KEY_BASE64").ok() {
            Some(s) => {
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(s.trim())
                    .map_err(|e| anyhow!("invalid POLICY_SIGNING_KEY_BASE64: {e}"))?;
                if bytes.len() != 32 {
                    return Err(anyhow!(
                        "POLICY_SIGNING_KEY_BASE64 must decode to 32 bytes (got {})",
                        bytes.len()
                    ));
                }
                let mut k = [0u8; 32];
                k.copy_from_slice(&bytes);
                Some(k)
            }
            None => None,
        };

        let enrollment_token_pepper = std::env::var("ENROLLMENT_TOKEN_PEPPER")
            .unwrap_or_else(|_| "dev-pepper-change-me".into())
            .into_bytes();

        let require_mtls = std::env::var("DEVICE_API_REQUIRE_MTLS")
            .map(|s| s == "true" || s == "1")
            .unwrap_or(false);
        let allow_dev_headers = app_env != "production";

        Ok(Self {
            app_env,
            bind_addr,
            public_base_url,
            database_url,
            database_max_connections,
            redis_url,
            cdn_base_url,
            cdn_signed_url_ttl: Duration::from_secs(cdn_signed_url_ttl_secs),
            object_store_endpoint,
            object_store_region,
            object_store_bucket,
            object_store_access_key,
            object_store_secret_key,
            object_store_force_path_style,
            policy_signing_key,
            enrollment_token_pepper,
            require_mtls,
            allow_dev_headers,
            default_checkin_interval: Duration::from_secs(3600),
            clock_skew_tolerance: Duration::from_secs(300),
            first_checkin_interval: Duration::from_secs(60),
        })
    }
}

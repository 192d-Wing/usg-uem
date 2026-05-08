//! Object-store gateway for application packages and agent installers.
//!
//! Wraps an S3-compatible client (`aws-sdk-s3`). Designed so the CDN layer
//! can sit in front of the same bucket. For dev, a MinIO instance with
//! path-style addressing is the default.

use std::time::Duration;

use thiserror::Error;
use tracing::info;

#[derive(Debug, Error)]
pub enum PackageServiceError {
    #[error("storage error: {0}")]
    Storage(String),
    #[error("invalid url: {0}")]
    Url(String),
}

#[derive(Debug, Clone)]
pub struct ObjectStoreConfig {
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    pub access_key: String,
    pub secret_key: String,
    pub force_path_style: bool,
    pub signed_url_ttl: Duration,
}

pub struct PackageStore {
    pub cfg: ObjectStoreConfig,
    pub client: aws_sdk_s3::Client,
}

impl PackageStore {
    pub async fn connect(cfg: ObjectStoreConfig) -> Result<Self, PackageServiceError> {
        info!(endpoint = %cfg.endpoint, bucket = %cfg.bucket, "configuring object store");

        let credentials = aws_credential_types::Credentials::new(
            cfg.access_key.clone(),
            cfg.secret_key.clone(),
            None,
            None,
            "static",
        );
        let region = aws_config::Region::new(cfg.region.clone());
        let conf = aws_sdk_s3::config::Builder::new()
            .endpoint_url(cfg.endpoint.clone())
            .region(region)
            .credentials_provider(credentials)
            .force_path_style(cfg.force_path_style)
            .behavior_version(aws_sdk_s3::config::BehaviorVersion::latest())
            .build();
        let client = aws_sdk_s3::Client::from_conf(conf);
        Ok(Self { cfg, client })
    }

    /// Best-effort bucket creation for dev.
    pub async fn ensure_bucket(&self) -> Result<(), PackageServiceError> {
        let _ = self
            .client
            .create_bucket()
            .bucket(&self.cfg.bucket)
            .send()
            .await; // ignore BucketAlreadyOwnedByYou
        Ok(())
    }

    /// Generate a (presigned) GET URL for a stored object.
    /// In dev, when MinIO sits behind a fixed CDN, callers can also build a
    /// public URL from `cdn_base_url + object_key`.
    pub async fn presign_get(&self, key: &str) -> Result<String, PackageServiceError> {
        let presigned = self
            .client
            .get_object()
            .bucket(&self.cfg.bucket)
            .key(key)
            .presigned(
                aws_sdk_s3::presigning::PresigningConfig::expires_in(self.cfg.signed_url_ttl)
                    .map_err(|e| PackageServiceError::Storage(e.to_string()))?,
            )
            .await
            .map_err(|e| PackageServiceError::Storage(e.to_string()))?;
        Ok(presigned.uri().to_string())
    }
}

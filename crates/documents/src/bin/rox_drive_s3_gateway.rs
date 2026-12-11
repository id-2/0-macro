//! Hardened S3-compatible HTTP gateway over Google Drive (`rox-drive-s3-gateway`).
//!
//! Exposes AWS SigV4-authenticated S3 endpoints (`PUT`, `HEAD`, `GET`, `GET Range`, `DELETE`,
//! `ListObjectsV2`), `GET /_rox/capacity`, and `GET /healthz`, backed by Rox's server-side
//! [`GoogleDriveAdapter`], envelope AES-256-GCM encryption, and deterministic `fileId` pointer
//! resolution.

use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::Context as _;
use documents::outbound::storage_provider::{
    DEFAULT_RESUMABLE_CHUNK_SIZE_BYTES, DriveOAuthRefreshConfig, DriveOwnerPolicy, DriveTransport,
    EnvelopeCipher, GoogleDriveAdapter, HttpDriveTransport, InMemoryS3PointerIndex,
    InMemoryStorageObjectRegistry, MasterKey, OwnerKeyRing, ROX_DRIVE_EXPECTED_OWNER_ENV,
    ROX_DRIVE_EXPECTED_OWNER_PERMISSION_ID_ENV, S3GatewayAuthConfig, S3GatewayConfig,
    S3GatewayState, S3PointerIndex, StorageObjectRegistry, s3_gateway_router,
};
use tracing_subscriber::EnvFilter;

fn required_env(name: &str) -> anyhow::Result<String> {
    let val = std::env::var(name)
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    val.with_context(|| format!("missing required environment variable `{name}`"))
}

fn optional_env(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

fn build_drive_transport() -> anyhow::Result<HttpDriveTransport> {
    let access_token = optional_env("ROX_DRIVE_ACCESS_TOKEN");
    let refresh_config = match (
        optional_env("ROX_DRIVE_OAUTH_CLIENT_ID"),
        optional_env("ROX_DRIVE_OAUTH_CLIENT_SECRET"),
        optional_env("ROX_DRIVE_OAUTH_REFRESH_TOKEN"),
    ) {
        (Some(client_id), Some(client_secret), Some(refresh_token)) => Some(
            DriveOAuthRefreshConfig::new(client_id, client_secret, refresh_token),
        ),
        (None, None, None) => None,
        _ => {
            anyhow::bail!(
                "incomplete OAuth refresh configuration: set ROX_DRIVE_OAUTH_CLIENT_ID, \
                 ROX_DRIVE_OAUTH_CLIENT_SECRET, and ROX_DRIVE_OAUTH_REFRESH_TOKEN together"
            );
        }
    };

    match (access_token, refresh_config) {
        (Some(token), Some(refresh)) => {
            Ok(HttpDriveTransport::new(token).with_oauth_refresh(refresh))
        }
        (Some(token), None) => Ok(HttpDriveTransport::new(token)),
        (None, Some(refresh)) => Ok(HttpDriveTransport::from_oauth_refresh(refresh)),
        (None, None) => anyhow::bail!(
            "configure either ROX_DRIVE_ACCESS_TOKEN or OAuth refresh credentials \
             (ROX_DRIVE_OAUTH_CLIENT_ID / ROX_DRIVE_OAUTH_CLIENT_SECRET / ROX_DRIVE_OAUTH_REFRESH_TOKEN)"
        ),
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_target(false)
        .init();

    let bind_addr: SocketAddr = optional_env("ROX_S3_GATEWAY_BIND_ADDR")
        .unwrap_or_else(|| "127.0.0.1:9090".to_owned())
        .parse()
        .context("invalid ROX_S3_GATEWAY_BIND_ADDR")?;

    let access_key_id = required_env("ROX_S3_GATEWAY_ACCESS_KEY_ID")?;
    let secret_access_key = required_env("ROX_S3_GATEWAY_SECRET_ACCESS_KEY")?;
    let region = optional_env("ROX_S3_GATEWAY_REGION").unwrap_or_else(|| "us-east-1".to_owned());

    let expected_owner_email = required_env(ROX_DRIVE_EXPECTED_OWNER_ENV)?;
    let expected_owner_permission_id = required_env(ROX_DRIVE_EXPECTED_OWNER_PERMISSION_ID_ENV)?;
    let env_name = optional_env("ROX_DRIVE_ENV").unwrap_or_else(|| "dev".to_owned());
    let safety_margin_bytes = optional_env("ROX_DRIVE_SAFETY_MARGIN_BYTES")
        .map(|v| {
            v.parse::<i64>()
                .context("invalid ROX_DRIVE_SAFETY_MARGIN_BYTES")
        })
        .transpose()?
        .unwrap_or(0);
    let chunk_size_bytes = optional_env("ROX_DRIVE_CHUNK_SIZE_BYTES")
        .map(|v| {
            v.parse::<usize>()
                .context("invalid ROX_DRIVE_CHUNK_SIZE_BYTES")
        })
        .transpose()?
        .unwrap_or(DEFAULT_RESUMABLE_CHUNK_SIZE_BYTES);

    let master_key_hex = required_env("ROX_DRIVE_MASTER_KEY_HEX")?;
    let master_key = MasterKey::from_hex(&master_key_hex)
        .context("ROX_DRIVE_MASTER_KEY_HEX must be 64 hex characters (32 bytes)")?;
    let key_ring = Arc::new(OwnerKeyRing::new(master_key));
    let cipher = EnvelopeCipher::new(key_ring);

    let transport = Arc::new(build_drive_transport()?);
    let registry = Arc::new(InMemoryStorageObjectRegistry::new());
    let pointers = Arc::new(InMemoryS3PointerIndex::new());

    let policy = DriveOwnerPolicy::new(
        expected_owner_email,
        expected_owner_permission_id,
        env_name.clone(),
    )
    .with_pool("google_drive_primary", safety_margin_bytes)
    .with_chunk_size(chunk_size_bytes);

    let drive_adapter = Arc::new(GoogleDriveAdapter::new(
        transport as Arc<dyn DriveTransport>,
        cipher,
        Arc::clone(&registry) as Arc<dyn StorageObjectRegistry>,
        policy,
    ));

    // Fail closed at boot if Google Drive credentials do not match ROX_DRIVE_EXPECTED_OWNER
    // and ROX_DRIVE_EXPECTED_OWNER_PERMISSION_ID. Never log owner email or OAuth tokens.
    let (about, _pool) = drive_adapter
        .verify_owner_and_about()
        .await
        .context("startup Google Drive owner verification failed")?;

    let mut auth = S3GatewayAuthConfig::new(access_key_id, secret_access_key, region.clone());
    if let Some(bearer) = optional_env("ROX_S3_GATEWAY_CAPACITY_BEARER_TOKEN") {
        auth = auth.with_capacity_bearer_token(bearer);
    }

    let mut gw_config = S3GatewayConfig::new(auth);
    if let Some(allowed) = optional_env("ROX_S3_GATEWAY_ALLOWED_BUCKETS") {
        let buckets: Vec<String> = allowed
            .split(',')
            .map(|b| b.trim().to_owned())
            .filter(|b| !b.is_empty())
            .collect();
        if !buckets.is_empty() {
            gw_config = gw_config.with_allowed_buckets(buckets);
        }
    }

    let state = Arc::new(S3GatewayState::new(
        drive_adapter,
        registry as Arc<dyn StorageObjectRegistry>,
        pointers as Arc<dyn S3PointerIndex>,
        gw_config,
    ));

    let listener = tokio::net::TcpListener::bind(bind_addr)
        .await
        .with_context(|| format!("failed to bind {bind_addr}"))?;

    tracing::info!(
        %bind_addr,
        %region,
        drive_env = %env_name,
        verified_owner_permission_id = %about.user.permission_id,
        total_bytes = ?about.storage_quota.limit,
        used_bytes = ?about.storage_quota.usage,
        "rox-drive-s3-gateway listening"
    );

    axum::serve(listener, s3_gateway_router(state))
        .await
        .context("s3 gateway server terminated with error")?;

    Ok(())
}

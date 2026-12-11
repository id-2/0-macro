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
    InMemoryStorageObjectRegistry, MasterKey, OwnerKeyRing, PgS3PointerIndex,
    PgStorageObjectRegistry, ROX_DRIVE_EXPECTED_OWNER_ENV,
    ROX_DRIVE_EXPECTED_OWNER_PERMISSION_ID_ENV, S3GatewayAuthConfig, S3GatewayConfig,
    S3GatewayState, S3PointerIndex, StorageObjectRegistry, s3_gateway_router,
};
use sqlx::postgres::PgPoolOptions;
use tracing_subscriber::EnvFilter;

const ALLOW_EPHEMERAL_MEMORY_ENV: &str = "ROX_S3_GATEWAY_ALLOW_EPHEMERAL_MEMORY";
const DEFAULT_DB_MAX_CONNECTIONS: u32 = 10;

fn required_env(name: &'static str) -> anyhow::Result<String> {
    let val = macro_env_var::optional_read_env_var(name)
        .ok()
        .flatten()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    val.with_context(|| format!("missing required environment variable `{name}`"))
}

fn optional_env(name: &'static str) -> Option<String> {
    macro_env_var::optional_read_env_var(name)
        .ok()
        .flatten()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

fn env_flag_true(name: &'static str) -> bool {
    optional_env(name).is_some_and(|v| v.eq_ignore_ascii_case("true"))
}

async fn build_indexes() -> anyhow::Result<(
    Arc<dyn StorageObjectRegistry>,
    Arc<dyn S3PointerIndex>,
    &'static str,
)> {
    if let Some(database_url) = optional_env("DATABASE_URL") {
        let max_connections = optional_env("ROX_S3_GATEWAY_DB_MAX_CONNECTIONS")
            .map(|v| {
                v.parse::<u32>()
                    .context("invalid ROX_S3_GATEWAY_DB_MAX_CONNECTIONS")
            })
            .transpose()?
            .unwrap_or(DEFAULT_DB_MAX_CONNECTIONS);
        let pool = PgPoolOptions::new()
            .max_connections(max_connections)
            .connect(&database_url)
            .await
            .context("failed to connect to PostgreSQL via DATABASE_URL")?;
        return Ok((
            Arc::new(PgStorageObjectRegistry::new(pool.clone())),
            Arc::new(PgS3PointerIndex::new(pool)),
            "postgres",
        ));
    }

    if env_flag_true(ALLOW_EPHEMERAL_MEMORY_ENV) {
        tracing::warn!(
            "DATABASE_URL is not set and {ALLOW_EPHEMERAL_MEMORY_ENV}=true is enabled; \
             starting with EPHEMERAL IN-MEMORY object registry and S3 pointer index — \
             all object pointers will be lost on restart and replicas will not share state \
             (local dev/testing only)"
        );
        return Ok((
            Arc::new(InMemoryStorageObjectRegistry::new()),
            Arc::new(InMemoryS3PointerIndex::new()),
            "in_memory_ephemeral",
        ));
    }

    anyhow::bail!(
        "missing required environment variable `DATABASE_URL`: rox-drive-s3-gateway requires \
         PostgreSQL to persist `storage_object_providers` and `rox_drive_s3_pointers` across \
         restarts and replicas (for local dev/testing only, explicitly set \
         {ALLOW_EPHEMERAL_MEMORY_ENV}=true to opt into ephemeral in-memory indexes)"
    )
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
    let (registry, pointers, index_backend) = build_indexes().await?;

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
        Arc::clone(&registry),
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
        registry,
        pointers,
        gw_config,
    ));

    let listener = tokio::net::TcpListener::bind(bind_addr)
        .await
        .with_context(|| format!("failed to bind {bind_addr}"))?;

    tracing::info!(
        %bind_addr,
        %region,
        drive_env = %env_name,
        index_backend,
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

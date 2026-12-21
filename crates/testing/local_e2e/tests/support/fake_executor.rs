//! Test-only deterministic executor double (`fake_executor`) for Rox extension
//! reliability and system acceptance tests (`A24/system-scenarios.md` §2-§4).
//!
//! Rules enforced:
//! - Zero `tokio::time::sleep` and zero polling loops.
//! - Time is strictly driven by [`FakeClock`].
//! - Interleavings are strictly driven by `tokio::sync::Barrier` / `oneshot`.
//! - Exposes an independent debug inspection view so tests verify executor-side
//!   state without trusting host-side projections.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, bail};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::{Barrier, oneshot};
use uuid::Uuid;

/// Deterministic monotonic clock injected into both host checks and `FakeExecutor`.
#[derive(Clone, Debug)]
pub struct FakeClock {
    epoch_secs: Arc<AtomicU64>,
}

impl FakeClock {
    pub fn new(start_epoch_secs: u64) -> Self {
        Self {
            epoch_secs: Arc::new(AtomicU64::new(start_epoch_secs)),
        }
    }

    pub fn now_secs(&self) -> u64 {
        self.epoch_secs.load(Ordering::SeqCst)
    }

    pub fn advance_secs(&self, delta: u64) -> u64 {
        self.epoch_secs.fetch_add(delta, Ordering::SeqCst) + delta
    }
}

/// Deterministic crash injection points for Scenario 03.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrashPoint {
    None,
    AfterIntentBeforeApply,
    AfterApplyBeforeConfirm,
    AfterConfirmBeforeAck,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutorLeaseRecord {
    pub lease_id: Uuid,
    pub generation: i64,
    pub owner_id: String,
    pub resource_key: String,
    pub instance_key: String,
    pub expires_at_secs: u64,
    pub stopped: bool,
    pub applied_effects: u32,
}

#[derive(Clone, Debug)]
pub struct ApplyRejection {
    pub lease_id: Uuid,
    pub reason: String,
}

#[derive(Clone)]
pub struct FakeExecutor {
    clock: FakeClock,
    link_up: Arc<AtomicBool>,
    verify_instance_key: Arc<AtomicBool>,
    crash_point: Arc<Mutex<CrashPoint>>,
    leases: Arc<Mutex<HashMap<Uuid, ExecutorLeaseRecord>>>,
    external_effects: Arc<Mutex<Vec<(Uuid, String)>>>,
    rejected_applies: Arc<Mutex<Vec<ApplyRejection>>>,
    quota_limit_per_install: Arc<AtomicU64>,
    install_usage: Arc<Mutex<HashMap<Uuid, u64>>>,
}

impl FakeExecutor {
    pub fn new(clock: FakeClock) -> Self {
        Self {
            clock,
            link_up: Arc::new(AtomicBool::new(true)),
            verify_instance_key: Arc::new(AtomicBool::new(true)),
            crash_point: Arc::new(Mutex::new(CrashPoint::None)),
            leases: Arc::new(Mutex::new(HashMap::new())),
            external_effects: Arc::new(Mutex::new(Vec::new())),
            rejected_applies: Arc::new(Mutex::new(Vec::new())),
            quota_limit_per_install: Arc::new(AtomicU64::new(100)),
            install_usage: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn set_link_up(&self, up: bool) {
        self.link_up.store(up, Ordering::SeqCst);
    }

    pub fn is_link_up(&self) -> bool {
        self.link_up.load(Ordering::SeqCst)
    }

    /// Negative-control switch for Scenario 02 (Tailnet port reuse).
    pub fn set_verify_instance_key(&self, enabled: bool) {
        self.verify_instance_key.store(enabled, Ordering::SeqCst);
    }

    pub fn set_crash_point(&self, point: CrashPoint) {
        *self.crash_point.lock().expect("crash_point lock") = point;
    }

    pub fn set_quota_limit(&self, limit: u64) {
        self.quota_limit_per_install.store(limit, Ordering::SeqCst);
    }

    /// Register a lease intent on the executor side.
    pub fn register_intent(
        &self,
        lease_id: Uuid,
        generation: i64,
        owner_id: impl Into<String>,
        resource_key: impl Into<String>,
        instance_key: impl Into<String>,
        ttl_secs: u64,
    ) -> Result<()> {
        if !self.is_link_up() {
            bail!("host_unavailable: executor link down");
        }
        let expires_at_secs = self.clock.now_secs() + ttl_secs;
        let mut leases = self.leases.lock().expect("leases lock");
        leases.insert(
            lease_id,
            ExecutorLeaseRecord {
                lease_id,
                generation,
                owner_id: owner_id.into(),
                resource_key: resource_key.into(),
                instance_key: instance_key.into(),
                expires_at_secs,
                stopped: false,
                applied_effects: 0,
            },
        );
        Ok(())
    }

    /// Apply an external effect for a lease, respecting crash points, link state,
    /// stopped status (Regression R3), and local TTL (Scenario 04).
    pub fn apply_effect(
        &self,
        lease_id: Uuid,
        generation: i64,
        effect_tag: impl Into<String>,
    ) -> Result<bool> {
        let effect_tag = effect_tag.into();
        let crash = *self.crash_point.lock().expect("crash_point lock");
        if crash == CrashPoint::AfterIntentBeforeApply {
            bail!("simulated_crash: after_intent_before_apply");
        }

        let now = self.clock.now_secs();
        let mut leases = self.leases.lock().expect("leases lock");
        let Some(rec) = leases.get_mut(&lease_id) else {
            self.rejected_applies
                .lock()
                .expect("rejected_applies lock")
                .push(ApplyRejection {
                    lease_id,
                    reason: "unknown_lease".to_string(),
                });
            return Ok(false);
        };

        if rec.stopped || rec.generation != generation {
            self.rejected_applies
                .lock()
                .expect("rejected_applies lock")
                .push(ApplyRejection {
                    lease_id,
                    reason: "stopped".to_string(),
                });
            return Ok(false);
        }

        if now >= rec.expires_at_secs {
            rec.stopped = true;
            self.rejected_applies
                .lock()
                .expect("rejected_applies lock")
                .push(ApplyRejection {
                    lease_id,
                    reason: "expired".to_string(),
                });
            return Ok(false);
        }

        // Idempotent effect execution per lease_id.
        if rec.applied_effects == 0 {
            rec.applied_effects = 1;
            self.external_effects
                .lock()
                .expect("external_effects lock")
                .push((lease_id, effect_tag));
        }

        if crash == CrashPoint::AfterApplyBeforeConfirm {
            bail!("simulated_crash: after_apply_before_confirm");
        }
        if crash == CrashPoint::AfterConfirmBeforeAck {
            bail!("simulated_crash: after_confirm_before_ack");
        }

        Ok(true)
    }

    /// Stop a lease ONLY when `(lease_id, generation)` match (Regression R5).
    pub fn stop_lease(&self, lease_id: Uuid, generation: i64) -> bool {
        let mut leases = self.leases.lock().expect("leases lock");
        if let Some(rec) = leases.get_mut(&lease_id) {
            if rec.generation == generation {
                rec.stopped = true;
                return true;
            }
        }
        false
    }

    /// Run executor-local TTL enforcement WITHOUT any host contact (Scenario 04).
    pub fn enforce_local_ttl(&self) -> Vec<Uuid> {
        let now = self.clock.now_secs();
        let mut expired = Vec::new();
        let mut leases = self.leases.lock().expect("leases lock");
        for rec in leases.values_mut() {
            if !rec.stopped && now >= rec.expires_at_secs {
                rec.stopped = true;
                expired.push(rec.lease_id);
            }
        }
        expired
    }

    /// Compensate (undo) an unconfirmed external effect after crash recovery (Scenario 03).
    pub fn compensate_effect(&self, lease_id: Uuid) -> usize {
        let mut effects = self.external_effects.lock().expect("external_effects lock");
        let before = effects.len();
        effects.retain(|(id, _)| *id != lease_id);
        let removed = before - effects.len();
        if let Some(rec) = self.leases.lock().expect("leases lock").get_mut(&lease_id) {
            rec.applied_effects = 0;
            rec.stopped = true;
        }
        removed
    }

    /// Acquire a per-install quota slot (Scenario 11).
    pub fn acquire_quota_slot(&self, install_id: Uuid) -> Result<()> {
        let limit = self.quota_limit_per_install.load(Ordering::SeqCst);
        let mut usage = self.install_usage.lock().expect("usage lock");
        let count = usage.entry(install_id).or_insert(0);
        if *count >= limit {
            bail!("quota_exceeded");
        }
        *count += 1;
        Ok(())
    }

    pub fn release_quota_slot(&self, install_id: Uuid) {
        let mut usage = self.install_usage.lock().expect("usage lock");
        if let Some(count) = usage.get_mut(&install_id) {
            *count = count.saturating_sub(1);
        }
    }

    /// Independent debug inspection of executor state.
    pub fn debug_active_leases(&self) -> Vec<ExecutorLeaseRecord> {
        self.leases
            .lock()
            .expect("leases lock")
            .values()
            .filter(|r| !r.stopped)
            .cloned()
            .collect()
    }

    pub fn debug_effect_count(&self, lease_id: Uuid) -> usize {
        self.external_effects
            .lock()
            .expect("external_effects lock")
            .iter()
            .filter(|(id, _)| *id == lease_id)
            .count()
    }

    pub fn debug_rejected_applies(&self) -> Vec<ApplyRejection> {
        self.rejected_applies
            .lock()
            .expect("rejected_applies lock")
            .clone()
    }

    /// Forward an application request over TCP to `target_addr` ONLY after
    /// verifying the target service presents the expected `instance_key` on
    /// the same connection (Scenario 02 — Tailnet port-reuse control).
    pub async fn forward_to_service(
        &self,
        target_addr: SocketAddr,
        expected_instance_key: &str,
        app_payload: &str,
    ) -> Result<String> {
        let mut stream = tokio::net::TcpStream::connect(target_addr)
            .await
            .context("connect to local target service")?;

        if self.verify_instance_key.load(Ordering::SeqCst) {
            // 1. Handshake phase: probe instance identity on the same connection.
            stream.write_all(b"PROBE_INSTANCE_KEY\n").await?;
            let mut key_buf = [0u8; 256];
            let n = stream.read(&mut key_buf).await?;
            let presented_key = String::from_utf8_lossy(&key_buf[..n]).trim().to_string();
            if presented_key != expected_instance_key {
                bail!("instance_mismatch: expected {expected_instance_key}, got {presented_key}");
            }
        }

        // 2. Application request phase: only reached when instance key matches (or guard disabled).
        stream
            .write_all(format!("APP:{app_payload}\n").as_bytes())
            .await?;
        let mut resp_buf = [0u8; 256];
        let n = stream.read(&mut resp_buf).await?;
        Ok(String::from_utf8_lossy(&resp_buf[..n]).trim().to_string())
    }
}

/// Lightweight local TCP service used by Scenario 02 (Services A and B sharing
/// one port sequentially). Independently records every application request it
/// receives so tests can prove Service B got 0 requests under Service A's grant.
pub struct LocalTargetService {
    pub addr: SocketAddr,
    app_requests: Arc<Mutex<Vec<String>>>,
    shutdown_tx: Option<oneshot::Sender<()>>,
    handle: Option<tokio::task::JoinHandle<()>>,
}

impl LocalTargetService {
    pub async fn bind(addr: SocketAddr, instance_key: impl Into<String>) -> Result<Self> {
        let listener = TcpListener::bind(addr)
            .await
            .with_context(|| format!("bind target service on {addr}"))?;
        let bound_addr = listener.local_addr()?;
        let instance_key = instance_key.into();
        let app_requests = Arc::new(Mutex::new(Vec::new()));
        let requests_clone = Arc::clone(&app_requests);
        let (shutdown_tx, mut shutdown_rx) = oneshot::channel::<()>();

        let handle = tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut shutdown_rx => break,
                    accept_res = listener.accept() => {
                        let Ok((mut stream, _)) = accept_res else { break };
                        let key = instance_key.clone();
                        let log = Arc::clone(&requests_clone);
                        tokio::spawn(async move {
                            let mut buf = [0u8; 512];
                            loop {
                                let Ok(n) = stream.read(&mut buf).await else { break };
                                if n == 0 { break; }
                                let line = String::from_utf8_lossy(&buf[..n]).trim().to_string();
                                if line == "PROBE_INSTANCE_KEY" {
                                    let _ = stream.write_all(format!("{key}\n").as_bytes()).await;
                                } else if let Some(payload) = line.strip_prefix("APP:") {
                                    log.lock().expect("log lock").push(payload.to_string());
                                    let _ = stream.write_all(format!("OK:{payload}\n").as_bytes()).await;
                                }
                            }
                        });
                    }
                }
            }
        });

        Ok(Self {
            addr: bound_addr,
            app_requests,
            shutdown_tx: Some(shutdown_tx),
            handle: Some(handle),
        })
    }

    pub fn app_request_log(&self) -> Vec<String> {
        self.app_requests.lock().expect("log lock").clone()
    }

    pub async fn stop(mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.await;
        }
    }
}

/// Deterministic barrier helper for in-flight revocation (Scenario 07).
pub struct InFlightCallGate {
    pub entered: Arc<Barrier>,
    pub release: Arc<Barrier>,
}

impl InFlightCallGate {
    pub fn new() -> Self {
        Self {
            entered: Arc::new(Barrier::new(2)),
            release: Arc::new(Barrier::new(2)),
        }
    }
}

//! Unit tests for `rox.agent.session-collab` (D14):
//! - Acceptance (§9): view-only, limited write, and idempotent fork sharing with audit trail.
//! - Negative: view-only refuses write & fork (both audited); revocation closes live viewer stream
//!   and blocks re-entry immediately.
//! - Cleanup: `diagnose` + `delete_data` clears extension storage while preserving forked copies.

use crate::session_collab::host::{CollabConfig, Host, SessionRecord, Stored};
use crate::session_collab::{
    AccessTier, AuditAction, ForkRequest, GrantRequest, PACKAGE_ID, PackageError, SessionCollab,
    fork_shared_session, grant_share, list_audit, open_shared_session, revoke_share,
    submit_shared_prompt, update_share,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

struct FakeHost {
    caps: BTreeSet<String>,
    config: CollabConfig,
    now: Mutex<u64>,
    sessions: Mutex<BTreeMap<String, SessionRecord>>,
    active_streams: Mutex<BTreeMap<(String, String), Vec<String>>>,
    prompts_received: Mutex<Vec<(String, String, String)>>,
    storage: Mutex<BTreeMap<String, Stored>>,
    seq: Mutex<usize>,
}

impl FakeHost {
    fn fixture() -> Self {
        let mut sessions = BTreeMap::new();
        sessions.insert(
            "S".to_owned(),
            SessionRecord {
                session_id: "S".to_owned(),
                owner_user_id: "owner-o".to_owned(),
                title: "Release Triage".to_owned(),
                finished_messages: vec![
                    "Inspect failing check".to_owned(),
                    "Found race condition in worker".to_owned(),
                ],
            },
        );
        Self {
            caps: BTreeSet::from([
                "sessions.read".to_owned(),
                "sessions.write".to_owned(),
                "sessions.start".to_owned(),
            ]),
            config: CollabConfig::default(),
            now: Mutex::new(1_700_000_000),
            sessions: Mutex::new(sessions),
            active_streams: Mutex::new(BTreeMap::new()),
            prompts_received: Mutex::new(Vec::new()),
            storage: Mutex::new(BTreeMap::new()),
            seq: Mutex::new(0),
        }
    }
}

impl Host for FakeHost {
    fn has_capability(&self, capability: &str) -> bool {
        self.caps.contains(capability)
    }

    fn config(&self) -> CollabConfig {
        self.config.clone()
    }

    fn now_epoch_secs(&self) -> u64 {
        *self.now.lock().unwrap()
    }

    async fn get_session(&self, session_id: &str) -> Result<SessionRecord, PackageError> {
        self.sessions
            .lock()
            .unwrap()
            .get(session_id)
            .cloned()
            .ok_or_else(|| PackageError::new("not_found", "session_not_found", "session not found"))
    }

    async fn open_viewer_stream(
        &self,
        session_id: &str,
        viewer_user_id: &str,
    ) -> Result<String, PackageError> {
        let mut seq = self.seq.lock().unwrap();
        *seq += 1;
        let stream_id = format!("stream-{}", *seq);
        self.active_streams
            .lock()
            .unwrap()
            .entry((session_id.to_owned(), viewer_user_id.to_owned()))
            .or_default()
            .push(stream_id.clone());
        Ok(stream_id)
    }

    async fn close_viewer_streams(
        &self,
        session_id: &str,
        viewer_user_id: &str,
    ) -> Result<usize, PackageError> {
        let removed = self
            .active_streams
            .lock()
            .unwrap()
            .remove(&(session_id.to_owned(), viewer_user_id.to_owned()))
            .map_or(0, |v| v.len());
        Ok(removed)
    }

    async fn submit_prompt(
        &self,
        session_id: &str,
        actor_user_id: &str,
        prompt: &str,
    ) -> Result<String, PackageError> {
        let mut seq = self.seq.lock().unwrap();
        *seq += 1;
        let id = format!("prompt-{}", *seq);
        self.prompts_received.lock().unwrap().push((
            session_id.to_owned(),
            actor_user_id.to_owned(),
            prompt.to_owned(),
        ));
        Ok(id)
    }

    async fn create_forked_session(
        &self,
        actor_user_id: &str,
        _source_session_id: &str,
        title: &str,
        finished_messages: Vec<String>,
    ) -> Result<SessionRecord, PackageError> {
        let mut seq = self.seq.lock().unwrap();
        *seq += 1;
        let child_id = format!("F{}", *seq);
        let rec = SessionRecord {
            session_id: child_id.clone(),
            owner_user_id: actor_user_id.to_owned(),
            title: title.to_owned(),
            finished_messages,
        };
        self.sessions.lock().unwrap().insert(child_id, rec.clone());
        Ok(rec)
    }

    async fn storage_get(&self, key: &str) -> Result<Option<Stored>, PackageError> {
        Ok(self.storage.lock().unwrap().get(key).cloned())
    }

    async fn storage_set(&self, key: &str, value: Value) -> Result<u64, PackageError> {
        let mut map = self.storage.lock().unwrap();
        let rev = map.get(key).map_or(0, |s| s.revision) + 1;
        map.insert(
            key.to_owned(),
            Stored {
                value,
                revision: rev,
            },
        );
        Ok(rev)
    }

    async fn storage_delete(&self, key: &str) -> Result<(), PackageError> {
        self.storage.lock().unwrap().remove(key);
        Ok(())
    }

    async fn storage_list(&self, prefix: &str, limit: usize) -> Result<Vec<String>, PackageError> {
        let map = self.storage.lock().unwrap();
        Ok(map
            .keys()
            .filter(|k| k.starts_with(prefix))
            .take(limit)
            .cloned()
            .collect())
    }
}

fn block_on<F: std::future::Future>(f: F) -> F::Output {
    use std::pin::pin;
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    fn noop(_: *const ()) {}
    fn clone(p: *const ()) -> RawWaker {
        RawWaker::new(p, &VTABLE)
    }
    static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) };
    let mut cx = Context::from_waker(&waker);
    let mut fut = pin!(f);
    match fut.as_mut().poll(&mut cx) {
        Poll::Ready(val) => val,
        Poll::Pending => panic!("fake host futures must complete immediately"),
    }
}

#[test]
fn acceptance_view_limited_write_and_idempotent_fork() {
    let host = FakeHost::fixture();

    // 1. Grant view-only, fork off.
    let grant = block_on(grant_share(
        &host,
        GrantRequest {
            owner_user_id: "owner-o".to_owned(),
            session_id: "S".to_owned(),
            grantee_user_id: "viewer-v".to_owned(),
            tier: AccessTier::View,
            allow_fork: false,
            ttl_hours: None,
        },
    ))
    .unwrap();
    assert_eq!(grant.tier, AccessTier::View);
    assert!(!grant.allow_fork);

    // Viewer opens S and gets finished history + live stream.
    let opened = block_on(open_shared_session(&host, "viewer-v", "S")).unwrap();
    assert_eq!(opened.finished_messages.len(), 2);
    assert_eq!(opened.tier, AccessTier::View);

    // 2. Owner upgrades to limited write + allow_fork = true.
    let updated = block_on(update_share(
        &host,
        "owner-o",
        "S",
        "viewer-v",
        AccessTier::Write,
        true,
    ))
    .unwrap();
    assert_eq!(updated.tier, AccessTier::Write);
    assert!(updated.allow_fork);

    // Viewer can submit a limited-write prompt and create an idempotent fork.
    let prompt_id = block_on(submit_shared_prompt(&host, "viewer-v", "S", "Try mutex")).unwrap();
    assert!(prompt_id.starts_with("prompt-"));
    assert_eq!(host.prompts_received.lock().unwrap().len(), 1);

    let fork1 = block_on(fork_shared_session(
        &host,
        ForkRequest {
            actor_user_id: "viewer-v".to_owned(),
            source_session_id: "S".to_owned(),
            operation_id: "fork-op-1".to_owned(),
        },
    ))
    .unwrap();
    assert_eq!(fork1.owner_user_id, "viewer-v");
    assert_eq!(fork1.copied_messages, 2);
    assert!(!fork1.replayed);

    let fork2 = block_on(fork_shared_session(
        &host,
        ForkRequest {
            actor_user_id: "viewer-v".to_owned(),
            source_session_id: "S".to_owned(),
            operation_id: "fork-op-1".to_owned(),
        },
    ))
    .unwrap();
    assert!(fork2.replayed);
    assert_eq!(fork2.child_session_id, fork1.child_session_id);
}

#[test]
fn negative_view_only_refuses_write_and_fork_and_revoke_blocks_reentry_immediately() {
    let host = FakeHost::fixture();

    block_on(grant_share(
        &host,
        GrantRequest {
            owner_user_id: "owner-o".to_owned(),
            session_id: "S".to_owned(),
            grantee_user_id: "viewer-v".to_owned(),
            tier: AccessTier::View,
            allow_fork: false,
            ttl_hours: None,
        },
    ))
    .unwrap();

    // Viewer opens stream.
    let _opened = block_on(open_shared_session(&host, "viewer-v", "S")).unwrap();
    assert_eq!(
        host.active_streams
            .lock()
            .unwrap()
            .get(&("S".to_owned(), "viewer-v".to_owned()))
            .map_or(0, Vec::len),
        1
    );

    // View-only refuses write.
    let write_err = block_on(submit_shared_prompt(&host, "viewer-v", "S", "rm -rf /"))
        .expect_err("view-only must refuse write");
    assert_eq!(write_err.code, "forbidden");
    assert_eq!(write_err.reason, "write_refused");
    assert!(host.prompts_received.lock().unwrap().is_empty());

    // View-only with allow_fork=false refuses fork.
    let fork_err = block_on(fork_shared_session(
        &host,
        ForkRequest {
            actor_user_id: "viewer-v".to_owned(),
            source_session_id: "S".to_owned(),
            operation_id: "fork-denied".to_owned(),
        },
    ))
    .expect_err("fork off must refuse fork");
    assert_eq!(fork_err.code, "forbidden");
    assert_eq!(fork_err.reason, "fork_refused");

    // Owner revokes access -> stream closed immediately.
    let closed = block_on(revoke_share(&host, "owner-o", "S", "viewer-v")).unwrap();
    assert_eq!(closed, 1);
    assert!(host.active_streams.lock().unwrap().is_empty());

    // Re-entry is blocked immediately with `revoked`.
    let reentry_err = block_on(open_shared_session(&host, "viewer-v", "S"))
        .expect_err("revoked viewer must not re-enter");
    assert_eq!(reentry_err.code, "forbidden");
    assert_eq!(reentry_err.reason, "revoked");

    // Verify audit trail captured Grant, PromptRefused, ForkRefused, Revoke, ReentryRefused.
    let audit = block_on(list_audit(&host, "S")).unwrap();
    let actions: Vec<AuditAction> = audit.iter().map(|r| r.action).collect();
    assert_eq!(
        actions,
        vec![
            AuditAction::Grant,
            AuditAction::PromptRefused,
            AuditAction::ForkRefused,
            AuditAction::Revoke,
            AuditAction::ReentryRefused,
        ]
    );
}

#[test]
fn cleanup_delete_data_and_diagnose() {
    let mut host = FakeHost::fixture();
    assert_eq!(PACKAGE_ID, "rox.agent.session-collab");
    assert!(SessionCollab::diagnose(&host).is_empty());

    block_on(grant_share(
        &host,
        GrantRequest {
            owner_user_id: "owner-o".to_owned(),
            session_id: "S".to_owned(),
            grantee_user_id: "viewer-v".to_owned(),
            tier: AccessTier::View,
            allow_fork: true,
            ttl_hours: None,
        },
    ))
    .unwrap();
    let forked = block_on(fork_shared_session(
        &host,
        ForkRequest {
            actor_user_id: "viewer-v".to_owned(),
            source_session_id: "S".to_owned(),
            operation_id: "op-keep".to_owned(),
        },
    ))
    .unwrap();

    assert!(!host.storage.lock().unwrap().is_empty());
    let deleted = block_on(SessionCollab::delete_data(&host)).unwrap();
    assert!(deleted >= 4); // share + 2 audit rows + fork op
    assert!(host.storage.lock().unwrap().is_empty());
    // Already-forked child session remains intact in Rox!
    assert!(
        host.sessions
            .lock()
            .unwrap()
            .contains_key(&forked.child_session_id)
    );

    host.caps.remove("sessions.write");
    let diag = SessionCollab::diagnose(&host);
    assert_eq!(diag.len(), 1);
    assert_eq!(diag[0].code, "permission_revoked");
}

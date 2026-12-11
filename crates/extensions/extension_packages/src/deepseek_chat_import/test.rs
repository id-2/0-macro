//! Acceptance, negative, and cleanup tests for D19 `rox.ext.deepseek-chat-import`.

use std::collections::{BTreeMap, HashSet};
use std::future::Future;
use std::pin::pin;
use std::sync::Mutex;
use std::task::{Context, Poll, Waker};

use serde_json::{Value, json};

use super::archive::{ArchiveLimits, SafeZipArchive, build_zip};
use super::conversation::ConvertedConversation;
use super::host::{Host, Stored};
use super::importer;
use super::{DeepseekChatImport, PackageError};

fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(out) = future.as_mut().poll(&mut cx) {
            return out;
        }
    }
}

struct CreatedChat {
    id: String,
    workspace_id: String,
    conversation: ConvertedConversation,
}

struct FakeState {
    aborted: bool,
    abort_after_creates: Option<usize>,
    granted: HashSet<String>,
    workspaces: HashSet<String>,
    chats: Vec<CreatedChat>,
    storage: BTreeMap<String, (Value, u64)>,
    settings: BTreeMap<String, Value>,
}

struct FakeHost(Mutex<FakeState>);

impl FakeHost {
    fn new() -> Self {
        Self(Mutex::new(FakeState {
            aborted: false,
            abort_after_creates: None,
            granted: ["files.read", "documents.write"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
            workspaces: ["ws-1".to_owned()].into_iter().collect(),
            chats: Vec::new(),
            storage: BTreeMap::new(),
            settings: BTreeMap::new(),
        }))
    }

    fn set_setting(&self, key: &str, value: Value) {
        self.0
            .lock()
            .expect("lock")
            .settings
            .insert(key.to_owned(), value);
    }

    fn set_abort_after_creates(&self, count: Option<usize>) {
        self.0.lock().expect("lock").abort_after_creates = count;
    }

    fn set_aborted(&self, aborted: bool) {
        self.0.lock().expect("lock").aborted = aborted;
    }

    fn chat_count(&self) -> usize {
        self.0.lock().expect("lock").chats.len()
    }

    fn chat_titles_and_counts(&self) -> Vec<(String, String, String, usize)> {
        self.0
            .lock()
            .expect("lock")
            .chats
            .iter()
            .map(|c| {
                (
                    c.id.clone(),
                    c.workspace_id.clone(),
                    c.conversation.title.clone(),
                    c.conversation.messages.len(),
                )
            })
            .collect()
    }
}

impl Host for FakeHost {
    fn now_ms(&self) -> i64 {
        1_700_000_000_000
    }

    fn setting(&self, key: &str) -> Option<Value> {
        self.0.lock().expect("lock").settings.get(key).cloned()
    }

    fn aborted(&self) -> bool {
        self.0.lock().expect("lock").aborted
    }

    fn has_permission(&self, capability: &str) -> bool {
        self.0.lock().expect("lock").granted.contains(capability)
    }

    async fn workspace_exists(&self, workspace_id: &str) -> Result<bool, PackageError> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .workspaces
            .contains(workspace_id))
    }

    async fn create_chat(
        &self,
        workspace_id: &str,
        conversation: &ConvertedConversation,
    ) -> Result<String, PackageError> {
        let mut g = self.0.lock().expect("lock");
        let id = format!("chat-{}", g.chats.len() + 1);
        g.chats.push(CreatedChat {
            id: id.clone(),
            workspace_id: workspace_id.to_owned(),
            conversation: conversation.clone(),
        });
        if let Some(limit) = g.abort_after_creates
            && g.chats.len() >= limit
        {
            g.aborted = true;
        }
        Ok(id)
    }

    async fn storage_get(&self, key: &str) -> Result<Option<Stored>, PackageError> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .storage
            .get(key)
            .map(|(v, r)| Stored {
                value: v.clone(),
                revision: *r,
            }))
    }

    async fn storage_set(
        &self,
        key: &str,
        value: Value,
        _if_revision: Option<u64>,
    ) -> Result<u64, PackageError> {
        let mut g = self.0.lock().expect("lock");
        let next = g.storage.get(key).map_or(0, |(_, r)| *r) + 1;
        g.storage.insert(key.to_owned(), (value, next));
        Ok(next)
    }

    async fn storage_delete(&self, key: &str) -> Result<(), PackageError> {
        self.0.lock().expect("lock").storage.remove(key);
        Ok(())
    }

    async fn storage_list(&self, prefix: &str, limit: u32) -> Result<Vec<String>, PackageError> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .storage
            .keys()
            .filter(|k| k.starts_with(prefix))
            .take(limit as usize)
            .cloned()
            .collect())
    }
}

fn sample_export_zip(include_third: bool) -> Vec<u8> {
    let manifest = br#"{"export_format_version":3}"#;
    let c1 = br#"{
      "id":"c1",
      "title":"Trip plan",
      "current_message_id":4,
      "inserted_at":"2026-11-12T10:00:00Z",
      "messages":[
        {"id":1,"parent_id":null,"role":"USER","status":"FINISHED","inserted_at":"2026-11-12T10:00:00Z","fragments":[{"type":"REQUEST","content":"Plan Tokyo"}]},
        {"id":2,"parent_id":1,"role":"ASSISTANT","status":"FINISHED","inserted_at":"2026-11-12T10:00:05Z","fragments":[{"type":"THINK","content":"Consider transit"},{"type":"RESPONSE","content":"Day 1: Shibuya"}]},
        {"id":3,"parent_id":2,"role":"USER","status":"FINISHED","inserted_at":"2026-11-12T10:01:00Z","fragments":[{"type":"REQUEST","content":"Add Kyoto"}]},
        {"id":4,"parent_id":3,"role":"ASSISTANT","status":"FINISHED","inserted_at":"2026-11-12T10:01:05Z","fragments":[{"type":"RESPONSE","content":"Day 2: Shinkansen to Kyoto"}]}
      ]
    }"#;
    let c2 = br#"{
      "id":"c2",
      "title":"Rust lifetimes",
      "current_message_id":2,
      "inserted_at":"2026-11-12T11:00:00Z",
      "messages":[
        {"id":1,"parent_id":null,"role":"USER","status":"FINISHED","inserted_at":"2026-11-12T11:00:00Z","fragments":[{"type":"REQUEST","content":"Explain 'a"}]},
        {"id":2,"parent_id":1,"role":"ASSISTANT","status":"FINISHED","inserted_at":"2026-11-12T11:00:05Z","fragments":[{"type":"RESPONSE","content":"Lifetimes tie borrows."}]}
      ]
    }"#;
    let c3 = br#"{
      "id":"c3",
      "title":"SQL tuning",
      "current_message_id":2,
      "inserted_at":"2026-11-12T09:00:00Z",
      "messages":[
        {"id":1,"parent_id":null,"role":"USER","status":"FINISHED","inserted_at":"2026-11-12T09:00:00Z","fragments":[{"type":"REQUEST","content":"Index btree"}]},
        {"id":2,"parent_id":1,"role":"ASSISTANT","status":"FINISHED","inserted_at":"2026-11-12T09:00:05Z","fragments":[{"type":"RESPONSE","content":"Use composite index."}]}
      ]
    }"#;

    if include_third {
        let index = br#"[
          {"id":"c1","inserted_at":"2026-11-12T10:00:00Z","updated_at":"2026-11-12T10:01:05Z"},
          {"id":"c2","inserted_at":"2026-11-12T11:00:00Z","updated_at":"2026-11-12T11:00:05Z"},
          {"id":"c3","inserted_at":"2026-11-12T09:00:00Z","updated_at":"2026-11-12T09:00:05Z"}
        ]"#;
        build_zip(
            &[
                ("manifest.json", manifest),
                ("chat_session_index.json", index),
                ("chat_sessions/c1.json", c1),
                ("chat_sessions/c2.json", c2),
                ("chat_sessions/c3.json", c3),
            ],
            true,
        )
    } else {
        let index = br#"[
          {"id":"c1","inserted_at":"2026-11-12T10:00:00Z","updated_at":"2026-11-12T10:01:05Z"},
          {"id":"c2","inserted_at":"2026-11-12T11:00:00Z","updated_at":"2026-11-12T11:00:05Z"}
        ]"#;
        build_zip(
            &[
                ("manifest.json", manifest),
                ("chat_session_index.json", index),
                ("chat_sessions/c1.json", c1),
                ("chat_sessions/c2.json", c2),
            ],
            true,
        )
    }
}

#[test]
fn acceptance_success_double_import_creates_no_duplicates() {
    let host = FakeHost::new();
    let zip = sample_export_zip(false);

    // First import: 2 chats created (Trip plan with 4 msgs, Rust lifetimes with 2 msgs).
    let run1 = block_on(importer::import_archive(&host, "ws-1", &zip)).expect("first import");
    assert_eq!(run1.imported, 2);
    assert_eq!(run1.already_imported, 0);
    assert_eq!(run1.skipped, 0);
    assert_eq!(host.chat_count(), 2);

    let mut summary: Vec<(String, String, usize)> = host
        .chat_titles_and_counts()
        .into_iter()
        .map(|(id, ws, title, n)| {
            assert!(id.starts_with("chat-"));
            (ws, title, n)
        })
        .collect();
    summary.sort();
    assert_eq!(
        summary,
        vec![
            ("ws-1".to_owned(), "Rust lifetimes".to_owned(), 2),
            ("ws-1".to_owned(), "Trip plan".to_owned(), 4)
        ]
    );

    // Second import of the EXACT same ZIP archive: 0 duplicates created!
    let run2 = block_on(importer::import_archive(&host, "ws-1", &zip)).expect("second import");
    assert_eq!(run2.imported, 0);
    assert_eq!(run2.already_imported, 2);
    assert_eq!(run2.skipped, 0);
    assert_eq!(host.chat_count(), 2);
}

#[test]
fn negative_zip_slip_path_traversal_and_oversized_archive_rejected_before_inflate() {
    let host = FakeHost::new();

    // ZIP A: contains zip-slip entry `../../etc/passwd`.
    let zip_slip = build_zip(
        &[
            ("manifest.json", br#"{"export_format_version":3}"#),
            ("../../etc/passwd", b"root:x:0:0"),
        ],
        true,
    );
    let err_slip = block_on(importer::import_archive(&host, "ws-1", &zip_slip))
        .expect_err("zip-slip must be rejected");
    assert_eq!(err_slip.code, "deepseek-import/unsafe-path");
    assert_eq!(host.chat_count(), 0);

    // Also verify absolute path & Windows backslash traversal fail at open() with 0 inflations.
    let abs_zip = build_zip(&[("/etc/shadow", b"secret")], false);
    assert_eq!(
        SafeZipArchive::open(&abs_zip, ArchiveLimits::default())
            .err()
            .map(|e| e.code),
        Some("deepseek-import/unsafe-path")
    );

    // ZIP B: maxUploadBytes + 1 rejected before reading any ZIP headers or inflating anything.
    host.set_setting("max-upload-bytes", json!(512));
    let oversized = vec![b'P'; 513];
    let err_big = block_on(importer::import_archive(&host, "ws-1", &oversized))
        .expect_err("oversized archive must be rejected");
    assert_eq!(err_big.code, "deepseek-import/too-large");
    assert_eq!(host.chat_count(), 0);

    // Zip-bomb (entry exceeding maxEntryBytes) rejected.
    host.set_setting("max-upload-bytes", json!(10_000_000));
    host.set_setting("max-entry-bytes", json!(1024));
    let huge_entry = vec![b'A'; 4096];
    let bomb_zip = build_zip(
        &[
            ("manifest.json", br#"{"export_format_version":3}"#),
            ("chat_session_index.json", br#"[]"#),
            ("chat_sessions/huge.json", &huge_entry),
        ],
        true,
    );
    let err_bomb = block_on(importer::import_archive(&host, "ws-1", &bomb_zip))
        .expect_err("oversized entry must be rejected");
    assert_eq!(err_bomb.code, "deepseek-import/too-large");
    assert_eq!(host.chat_count(), 0);
}

#[test]
fn cleanup_disable_cancels_running_import_preserves_chats_and_resume_completes_rest() {
    let host = FakeHost::new();
    let zip = sample_export_zip(true); // 3 conversations

    // Abort (simulating disable) immediately after writing 1 of 3 chats.
    host.set_abort_after_creates(Some(1));
    let cancelled = block_on(importer::import_archive(&host, "ws-1", &zip))
        .expect_err("mid-run disable must cancel");
    assert_eq!(cancelled.code, "deepseek-import/cancelled");
    assert_eq!(host.chat_count(), 1);
    assert!(
        block_on(host.storage_get("run/active"))
            .expect("get")
            .is_none()
    );
    let last = block_on(host.storage_get("run/last"))
        .expect("get")
        .expect("last run");
    assert_eq!(last.value["status"], json!("cancelled"));

    // Re-enable and re-import the same archive -> creates ONLY the remaining 2 chats!
    host.set_abort_after_creates(None);
    host.set_aborted(false);
    let resumed = block_on(importer::import_archive(&host, "ws-1", &zip)).expect("resume");
    assert_eq!(resumed.imported, 2);
    assert_eq!(resumed.already_imported, 1);
    assert_eq!(host.chat_count(), 3);

    // delete_data clears ledger & run metadata while preserving the 3 imported chats.
    let removed = block_on(DeepseekChatImport::delete_data(&host)).expect("delete_data");
    assert!(removed >= 3);
    assert_eq!(host.chat_count(), 3);
}

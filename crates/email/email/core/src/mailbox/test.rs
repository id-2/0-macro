use super::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;
use tokio::sync::Mutex;

/// Long enough for any of these operations to finish, short of forever.
const NEVER: Duration = Duration::from_secs(600);

fn lock_timeout() -> MailboxError {
    MailboxError::database(DatabaseFailure::Sqlstate(
        crate::models::error::LOCK_NOT_AVAILABLE.into(),
    ))
}

/// The renewal comes due while the operation's open transaction holds the
/// row the renewal updates, as a message's ingest holds its queue row.
#[tokio::test(start_paused = true)]
async fn a_renewal_waiting_on_the_operations_row_lets_the_operation_finish() {
    let queue_row = Mutex::new(());
    let renewals = AtomicU32::new(0);
    let operation = async {
        let _locked = queue_row.lock().await;
        tokio::time::sleep(Duration::from_secs(45)).await;
        Ok("imported")
    };

    let result = tokio::time::timeout(
        NEVER,
        maintain_lease(operation, || async {
            let _waits = queue_row.lock().await;
            renewals.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }),
    )
    .await;

    assert!(matches!(result, Ok(Ok("imported"))), "{result:?}");
    // The renewal that waited on the row ran once the operation released it.
    assert_eq!(renewals.load(Ordering::SeqCst), 1);
}

#[tokio::test(start_paused = true)]
async fn a_renewal_that_times_out_on_a_lock_is_tried_at_the_next_tick() {
    let renewals = AtomicU32::new(0);
    let operation = async {
        tokio::time::sleep(Duration::from_secs(75)).await;
        Ok("imported")
    };

    let result = maintain_lease(operation, || {
        let renewal = renewals.fetch_add(1, Ordering::SeqCst);
        async move {
            if renewal == 0 {
                Err(lock_timeout())
            } else {
                Ok(())
            }
        }
    })
    .await;

    assert!(matches!(result, Ok("imported")), "{result:?}");
    assert_eq!(renewals.load(Ordering::SeqCst), 2);
}

#[tokio::test(start_paused = true)]
async fn a_lost_lease_still_cancels_the_operation() {
    let operation = async {
        tokio::time::sleep(Duration::from_secs(45)).await;
        Ok("imported")
    };

    let result = maintain_lease(operation, || async { Err(MailboxError::Stale) }).await;

    assert!(matches!(result, Err(MailboxError::Stale)), "{result:?}");
}

/// The last row of an import, which Graph answers 404 for. Settling it as
/// absent and completing it each hold its queue row longer than a renewal
/// interval, as the completion that queued the whole mailbox's attachment
/// rechecks did; a renewal of its lease waits on that row.
#[derive(Default)]
struct LastImportRow {
    queue_row: Mutex<()>,
    claimed: AtomicBool,
    completed: AtomicBool,
    released: AtomicBool,
}

impl LastImportRow {
    fn lease() -> MessageLease {
        MessageLease {
            mailbox: MailboxKey {
                link_id: Uuid::nil(),
                sync_generation: 1,
                grant_generation: 1,
            },
            provider_id: ProviderId::new("last-import-row").expect("valid provider id"),
            revision: 1,
            lease_id: Uuid::nil(),
            is_import: true,
            attempts: 1,
            unfinished_claims: 0,
            notification: None,
            from_notification: false,
            claim: claim::MessageClaim::Import,
        }
    }

    /// Holds the queue row as an open transaction would.
    async fn hold_row(&self) {
        let _locked = self.queue_row.lock().await;
        tokio::time::sleep(Duration::from_secs(45)).await;
    }
}

impl MailboxSyncRepository for Arc<LastImportRow> {
    async fn renew(&self, lease: SyncLease<'_>) -> Result<(), MailboxError> {
        assert!(matches!(lease, SyncLease::Message(_)));
        let _waits = self.queue_row.lock().await;
        if self.completed.load(Ordering::SeqCst) {
            // Completion deleted the leased row.
            return Err(MailboxError::Stale);
        }
        Ok(())
    }
    async fn claim_catalog(&self, _: Uuid) -> Result<SyncClaim<CatalogLease>, MailboxError> {
        unreachable!("a message read claims no catalog")
    }
    async fn commit_catalog(
        &self,
        _: &CatalogLease,
        _: &[MailFolder],
        _: Option<&[ProviderId]>,
    ) -> Result<Option<ImportCompleted>, MailboxError> {
        unreachable!("a message read commits no catalog")
    }
    async fn release_catalog(&self, _: &CatalogLease, _: SyncRetry) -> Result<(), MailboxError> {
        unreachable!("a message read releases no catalog")
    }
    async fn mark_no_mailbox(&self, _: &CatalogLease) -> Result<u32, MailboxError> {
        unreachable!("a message read marks no mailbox")
    }
    async fn claim_stream(
        &self,
        _: Uuid,
        _: StreamClaim,
    ) -> Result<SyncClaim<StreamLease>, MailboxError> {
        unreachable!("a message read claims no stream")
    }
    async fn commit_page(
        &self,
        _: &StreamLease,
        _: &MailboxChangePage,
        _: PollSchedule,
    ) -> Result<CommittedPage, MailboxError> {
        unreachable!("a message read commits no page")
    }
    async fn reset_stream(&self, _: &StreamLease) -> Result<(), MailboxError> {
        unreachable!("a message read resets no stream")
    }
    async fn open_live_pass(&self, _: &StreamLease) -> Result<(), MailboxError> {
        unreachable!("a message read opens no live pass")
    }
    async fn restart_live_pass(&self, _: &StreamLease) -> Result<(), MailboxError> {
        unreachable!("a message read restarts no live pass")
    }
    async fn release_stream(&self, _: &StreamLease, _: SyncRetry) -> Result<(), MailboxError> {
        unreachable!("a message read releases no stream")
    }
    async fn pace_import(&self, _: &StreamLease, _: u32, _: u32) -> Result<bool, MailboxError> {
        unreachable!("a message read paces no import")
    }
    async fn claim_message(&self, _: Uuid) -> Result<SyncClaim<MessageLease>, MailboxError> {
        if self.claimed.swap(true, Ordering::SeqCst) {
            return Ok(SyncClaim::Idle);
        }
        Ok(SyncClaim::Acquired(LastImportRow::lease()))
    }
    async fn folders(&self, _: MailboxKey) -> Result<Vec<MailFolder>, MailboxError> {
        Ok(Vec::new())
    }
    async fn recoverable_folders(&self, _: MailboxKey) -> Result<Vec<ProviderId>, MailboxError> {
        unreachable!("Graph answers 404 for the row")
    }
    async fn wake_catalog(&self, _: MailboxKey) -> Result<(), MailboxError> {
        unreachable!("Graph answers 404 for the row")
    }
    async fn import_round_started(
        &self,
        _: MailboxKey,
        _: &ProviderId,
    ) -> Result<Option<chrono::DateTime<chrono::Utc>>, MailboxError> {
        unreachable!("Graph answers 404 for the row")
    }
    async fn complete_message(
        &self,
        _: &MessageLease,
    ) -> Result<Option<ImportCompleted>, MailboxError> {
        self.hold_row().await;
        self.completed.store(true, Ordering::SeqCst);
        Ok(None)
    }
    async fn release_message(&self, _: &MessageLease, _: MessageRetry) -> Result<(), MailboxError> {
        self.released.store(true, Ordering::SeqCst);
        Ok(())
    }
}

impl MailboxIngest for Arc<LastImportRow> {
    async fn sender_blocked(&self, _: MailboxKey, _: &str) -> Result<bool, MailboxError> {
        Ok(false)
    }
    async fn ingest_blocked(
        &self,
        _: &MessageLease,
        _: MailboxMessage,
        _: BlockedSenderDestination,
    ) -> Result<(), MailboxError> {
        unreachable!("Graph answers 404 for the row")
    }
    async fn ingest(&self, _: &MessageLease, _: MailboxMessage) -> Result<(), MailboxError> {
        unreachable!("Graph answers 404 for the row")
    }
    async fn absent(&self, _: &MessageLease) -> Result<(), MailboxError> {
        self.hold_row().await;
        Ok(())
    }
    async fn stored(&self, _: &MessageLease) -> Result<bool, MailboxError> {
        unreachable!("the row is import work, not a notified message")
    }
}

/// Answers every message read with Graph's 404.
struct GoneFromGraph;

impl MailboxGateway for Arc<GoneFromGraph> {
    async fn folders(&self, _: MailboxKey) -> Result<MailFolderCatalog, EmailApiError> {
        unreachable!("a message read lists no folders")
    }
    async fn changes(
        &self,
        _: MailboxKey,
        _: &ProviderId,
        _: Option<&StreamToken>,
        _: RoundStart,
    ) -> Result<MailboxChangePage, EmailApiError> {
        unreachable!("a message read reads no folder page")
    }
    async fn message(
        &self,
        _: MailboxKey,
        _: &ProviderId,
        _: &[MailFolder],
    ) -> Result<Option<MailboxMessage>, EmailApiError> {
        Ok(None)
    }
    async fn admitted_requests(&self, _: MailboxKey) -> Option<u64> {
        None
    }
}

#[tokio::test(start_paused = true)]
async fn the_last_import_row_completes_when_settling_it_outlasts_a_renewal() {
    let row = Arc::new(LastImportRow::default());
    let graph = Arc::new(GoneFromGraph);
    let service = MailboxSyncService::new(row.clone(), graph.clone(), graph, row.clone());

    let result = tokio::time::timeout(NEVER, service.reconcile_once()).await;

    assert!(matches!(result, Ok(Ok(true))), "{result:?}");
    assert!(row.completed.load(Ordering::SeqCst));
    assert!(!row.released.load(Ordering::SeqCst));
}

mod historical_import {
    use crate::mail_import::{models::*, *};
    use chrono::{DateTime, Utc};
    use uuid::Uuid;
    fn manifest() -> CreateImport {
        CreateImport {
            id: Uuid::now_v7(),
            target_link_id: Uuid::now_v7(),
            fallback_received_at: DateTime::from_timestamp_micros(Utc::now().timestamp_micros())
                .unwrap(),
            entries: vec![ImportEntry {
                key: "one".into(),
                filename: "one.eml".into(),
                sha256: "a".repeat(64),
                size: 100,
                received_at: None,
                is_read: false,
                is_starred: false,
                folders: vec!["Archive/2024".into()],
            }],
            source: None,
        }
    }
    #[test]
    fn a_source_names_each_folder_once_by_digest() {
        let mut input = manifest();
        let cursor = ImportFolderCursor {
            folder: "f".repeat(64),
            uid_validity: 7,
            last_uid: 0,
        };
        let source = ImportSource {
            key: "e".repeat(64),
            kind: ImportSourceKind::Imap,
            reset: false,
            cursors: vec![cursor.clone()],
        };
        input.source = Some(source.clone());
        assert!(validate_manifest(&input).is_ok());
        for broken in [
            ImportSource {
                key: "person@example.invalid".into(),
                ..source.clone()
            },
            ImportSource {
                cursors: vec![cursor.clone(), cursor.clone()],
                ..source.clone()
            },
            ImportSource {
                cursors: vec![ImportFolderCursor {
                    folder: "INBOX".into(),
                    ..cursor.clone()
                }],
                ..source.clone()
            },
            ImportSource {
                cursors: vec![ImportFolderCursor {
                    uid_validity: 0,
                    ..cursor
                }],
                ..source
            },
        ] {
            input.source = Some(broken);
            assert!(matches!(
                validate_manifest(&input),
                Err(ImportError::Invalid(_))
            ));
        }
        // A manifest without a source keeps its earlier JSON.
        input.source = None;
        assert!(
            serde_json::to_value(&input)
                .unwrap()
                .get("source")
                .is_none()
        );
    }
    #[test]
    fn a_rollback_takes_back_only_untouched_messages() {
        use crate::mail_import::rollback::{ImportedMessageFacts, is_unchanged, require_finished};
        let mut entry = manifest().entries.remove(0);
        entry.folders = vec!["Inbox".into(), "Archive".into(), "Work/2024".into()];
        let untouched = ImportedMessageFacts {
            labels: vec!["Work/2024".into(), "INBOX".into()],
            ..Default::default()
        };
        assert!(is_unchanged(&entry, &untouched));
        let with_labels = |labels: &[&str]| ImportedMessageFacts {
            labels: labels.iter().map(|label| (*label).into()).collect(),
            ..Default::default()
        };
        assert!(
            is_unchanged(&entry, &with_labels(&["INBOX", "Work/2024", "UNREAD"])),
            "marking a message unread files it nowhere"
        );
        for moved in [
            with_labels(&["Work/2024"]),
            with_labels(&["INBOX", "Work/2024", "TRASH"]),
            with_labels(&["INBOX", "Work/2024", "Later"]),
        ] {
            assert!(!is_unchanged(&entry, &moved), "{:?}", moved.labels);
        }
        assert!(!is_unchanged(
            &entry,
            &ImportedMessageFacts {
                is_starred: true,
                ..untouched.clone()
            }
        ));
        assert!(!is_unchanged(
            &entry,
            &ImportedMessageFacts {
                in_use: true,
                ..untouched
            }
        ));
        for state in [ImportState::Completed, ImportState::Cancelled] {
            assert!(require_finished(state).is_ok());
        }
        for state in [
            ImportState::Planned,
            ImportState::Running,
            ImportState::Paused,
        ] {
            assert!(matches!(
                require_finished(state),
                Err(ImportError::Conflict(_))
            ));
        }
    }
    #[test]
    fn immutable_manifest_rejects_duplicate_occurrences_and_unsafe_paths() {
        let mut input = manifest();
        assert!(validate_manifest(&input).is_ok());
        input.entries.push(input.entries[0].clone());
        assert!(matches!(
            validate_manifest(&input),
            Err(ImportError::Invalid(_))
        ));
        input.entries.pop();
        for folder in ["/Inbox", "Archive//2024", "Archive/../Inbox", "Archive/."] {
            input.entries[0].folders = vec![folder.into()];
            assert!(matches!(
                validate_manifest(&input),
                Err(ImportError::Invalid(_))
            ));
        }
    }
    #[test]
    fn folders_map_system_roles_and_reject_other_system_label_ids() {
        use ImportDestination::*;
        for (folder, expected) in [
            ("INBOX", Some(System("INBOX"))),
            ("Inbox", Some(System("INBOX"))),
            ("Sent", Some(System("SENT"))),
            ("Drafts", Some(System("DRAFT"))),
            ("Archive", Some(Archive)),
            ("Archive/2024", Some(User("Archive/2024"))),
            ("Sent Items", Some(User("Sent Items"))),
            ("Trash", Some(User("Trash"))),
            ("TRASH", None),
            ("UNREAD", None),
            ("CATEGORY_SOCIAL", None),
        ] {
            assert_eq!(import_destination(folder), expected, "{folder}");
        }
        let long = format!("{}/{}", "a".repeat(150), "b".repeat(150));
        assert_eq!(import_destination(&long), None);
        // Frozen manifests stay valid; such paths remain provenance only.
        let mut input = manifest();
        input.entries[0].folders = vec!["Work".into(), "SPAM".into(), long];
        assert!(validate_manifest(&input).is_ok());
    }
    #[test]
    fn manifest_enforces_message_count_and_total_byte_limits() {
        let mut input = manifest();
        input.entries[0].size = 0;
        assert!(matches!(
            validate_manifest(&input),
            Err(ImportError::Invalid("messages must not be empty"))
        ));
        input.entries[0].size = u64::try_from(MAX_IMPORT_MESSAGE_BYTES + 1).unwrap();
        assert!(matches!(
            validate_manifest(&input),
            Err(ImportError::TooLarge)
        ));
        input.entries[0].size = u64::try_from(MAX_IMPORT_MESSAGE_BYTES).unwrap();
        input.entries = (0..65)
            .map(|i| {
                let mut entry = input.entries[0].clone();
                entry.key = i.to_string();
                entry
            })
            .collect();
        assert!(matches!(
            validate_manifest(&input),
            Err(ImportError::TooLarge)
        ));
        input.entries = (0..1001)
            .map(|i| {
                let mut entry = input.entries[0].clone();
                entry.key = i.to_string();
                entry.size = 1;
                entry
            })
            .collect();
        assert!(matches!(
            validate_manifest(&input),
            Err(ImportError::Invalid(_))
        ));
    }
    #[test]
    fn manifest_rejects_timestamp_precision_that_postgres_would_truncate() {
        let mut input = manifest();
        let mut json = serde_json::to_value(&input).unwrap();
        json["entries"][0]["received_at"] = serde_json::json!("2020-01-01T00:00:00.0000000001Z");
        assert!(serde_json::from_value::<CreateImport>(json).is_err());
        assert!(
            serde_json::from_value::<ImportCursor>(serde_json::json!({
                "id": input.id,
                "created_at": "2020-01-01T00:00:00.0000000001Z"
            }))
            .is_err()
        );
        for value in [
            "2020-01-01T00:00:00.1234567Z",
            "2020-01-01T00:00:00.12345678Z",
            "2020-01-01T00:00:00.123456789Z",
        ] {
            input.entries[0].received_at = Some(value.parse().unwrap());
            assert!(matches!(
                validate_manifest(&input),
                Err(ImportError::Invalid(_))
            ));
            assert!(
                serde_json::from_value::<ImportCursor>(serde_json::json!({
                    "id": input.id,
                    "created_at": value
                }))
                .is_err()
            );
        }
        input.entries[0].received_at = None;
        input.fallback_received_at = "2020-01-01T00:00:00.000000001Z".parse().unwrap();
        assert!(matches!(
            validate_manifest(&input),
            Err(ImportError::Invalid(_))
        ));
    }
    #[test]
    fn control_never_reopens_terminal_jobs_or_uploads_before_start() {
        assert!(matches!(
            require_running(ImportState::Planned),
            Err(ImportError::Conflict(_))
        ));
        assert!(matches!(
            transition(ImportState::Cancelled, ImportAction::Resume),
            Err(ImportError::Cancelled)
        ));
        assert!(matches!(
            transition(ImportState::Completed, ImportAction::Start),
            Err(ImportError::Conflict(_))
        ));
        assert_eq!(
            transition(ImportState::Running, ImportAction::Pause).unwrap(),
            ImportState::Paused
        );
        assert_eq!(
            transition(ImportState::Paused, ImportAction::Resume).unwrap(),
            ImportState::Running
        );
        assert_eq!(
            transition(ImportState::Cancelled, ImportAction::Cancel).unwrap(),
            ImportState::Cancelled
        );
    }

    struct ParsingRepository {
        job: ImportJob,
        allow_full_read: bool,
    }

    struct UnusedImportRemovals;
    impl ImportRemovals for UnusedImportRemovals {
        fn removed(
            &self,
            _: &rox_user_id::user_id::RoxUserIdStr<'static>,
            _: Uuid,
            _: &[crate::mail_import::rollback::RemovedMessage],
        ) {
            panic!("an upload must not remove messages");
        }
    }

    impl ImportRepository for ParsingRepository {
        async fn rollback_report(
            &self,
            _: &rox_user_id::user_id::RoxUserIdStr<'static>,
            _: Uuid,
        ) -> Result<ImportRollbackReport, ImportError> {
            Err(ImportError::Infrastructure)
        }
        async fn rollback_batch(
            &self,
            _: &rox_user_id::user_id::RoxUserIdStr<'static>,
            _: Uuid,
            _: i32,
        ) -> Result<crate::mail_import::rollback::RollbackBatch, ImportError> {
            Err(ImportError::Infrastructure)
        }
        async fn create(
            &self,
            _: &rox_user_id::user_id::RoxUserIdStr<'static>,
            _: &CreateImport,
        ) -> Result<ImportJob, ImportError> {
            Err(ImportError::Infrastructure)
        }
        async fn list(
            &self,
            _: &rox_user_id::user_id::RoxUserIdStr<'static>,
            _: Option<&ImportCursor>,
        ) -> Result<ImportPage, ImportError> {
            Err(ImportError::Infrastructure)
        }
        async fn get(
            &self,
            _: &rox_user_id::user_id::RoxUserIdStr<'static>,
            _: Uuid,
        ) -> Result<ImportJob, ImportError> {
            assert!(
                self.allow_full_read,
                "a compact receipt must not load the ledger"
            );
            Ok(self.job.clone())
        }
        async fn get_item(
            &self,
            _: &rox_user_id::user_id::RoxUserIdStr<'static>,
            id: Uuid,
            key: &str,
        ) -> Result<ImportItemSnapshot, ImportError> {
            if self.job.id != id {
                return Err(ImportError::NotFound);
            }
            let item = self
                .job
                .entries
                .iter()
                .find(|item| item.entry.key == key)
                .ok_or(ImportError::NotFound)?;
            Ok(ImportItemSnapshot {
                receipt: ImportItemReceipt {
                    job_id: id,
                    target_link_id: self.job.target_link_id,
                    job_state: self.job.state,
                    item: item.clone(),
                    updated_at: self.job.updated_at,
                },
                fallback_received_at: self.job.fallback_received_at,
            })
        }
        async fn control(
            &self,
            _: &rox_user_id::user_id::RoxUserIdStr<'static>,
            _: Uuid,
            _: ImportAction,
        ) -> Result<ImportJob, ImportError> {
            Err(ImportError::Infrastructure)
        }
        async fn stage(
            &self,
            _: &rox_user_id::user_id::RoxUserIdStr<'static>,
            _: Uuid,
            _: &str,
            _: &[ImportBlob],
            _: ImportReceiptKind,
        ) -> Result<Option<ImportUploadReceipt>, ImportError> {
            Err(ImportError::Infrastructure)
        }
        async fn commit(
            &self,
            _: &rox_user_id::user_id::RoxUserIdStr<'static>,
            _: Uuid,
            _: &str,
            _: email_types::service::message::Message,
            _: &[ImportBlob],
            _: ImportReceiptKind,
        ) -> Result<ImportUploadReceipt, ImportError> {
            Err(ImportError::Infrastructure)
        }
        async fn failed(
            &self,
            _: &rox_user_id::user_id::RoxUserIdStr<'static>,
            _: Uuid,
            _: &str,
            _: &'static str,
            _: ImportItemState,
        ) -> Result<(), ImportError> {
            Ok(())
        }
    }

    struct UnusedImportStorage;
    impl ImportStorage for UnusedImportStorage {
        async fn put(&self, _: &ImportObject) -> Result<(), ImportError> {
            panic!("the controlled parser never produces stored objects")
        }
    }

    struct ParsingRelease(std::sync::Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>);
    impl Drop for ParsingRelease {
        fn drop(&mut self) {
            *self.0.0.lock().unwrap() = true;
            self.0.1.notify_all();
        }
    }

    struct ControlledImportParser {
        started: tokio::sync::mpsc::UnboundedSender<()>,
        release: std::sync::Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>,
    }
    impl ImportParser for ControlledImportParser {
        fn parse(
            &self,
            _: Uuid,
            _: Uuid,
            _: &ImportEntry,
            _: DateTime<Utc>,
            _: &[u8],
        ) -> Result<ParsedImport, ImportError> {
            self.started.send(()).unwrap();
            let (released, waited) = self
                .release
                .1
                .wait_timeout_while(
                    self.release.0.lock().unwrap(),
                    std::time::Duration::from_secs(3),
                    |released| !*released,
                )
                .unwrap();
            drop(released);
            if waited.timed_out() {
                return Err(ImportError::Invalid("fixture parser wait expired"));
            }
            Err(ImportError::Invalid("fixture parser released"))
        }
    }

    #[tokio::test]
    async fn compact_terminal_replay_preserves_the_tombstone_and_requires_frozen_bytes() {
        use sha2::{Digest, Sha256};
        use std::sync::{Arc, Condvar, Mutex};

        let raw = b"Subject: archived\r\n\r\nbody";
        let mut input = manifest();
        input.entries[0].size = raw.len() as u64;
        input.entries[0].sha256 = format!("{:x}", Sha256::digest(raw));
        let message_id = Uuid::now_v7();
        let job = ImportJob {
            id: input.id,
            target_link_id: input.target_link_id,
            state: ImportState::Cancelled,
            entries: vec![ImportItem {
                entry: input.entries[0].clone(),
                state: ImportItemState::Imported,
                message_id: Some(message_id),
                thread_id: Some(Uuid::now_v7()),
                deleted: true,
                already_present: false,
                rollback: None,
                error: None,
            }],
            counts: ImportCounts::default(),
            fallback_received_at: input.fallback_received_at,
            source: None,
            rolled_back_at: None,
            created_at: input.fallback_received_at,
            updated_at: input.fallback_received_at,
        };
        let (started, processing) = tokio::sync::mpsc::unbounded_channel();
        drop(processing); // A terminal replay must never run the parser.
        let service = MailImportService::new(
            ParsingRepository {
                job,
                allow_full_read: false,
            },
            ControlledImportParser {
                started,
                release: Arc::new((Mutex::new(false), Condvar::new())),
            },
            UnusedImportStorage,
            UnusedImportRemovals,
        );
        let actor =
            rox_user_id::user_id::RoxUserIdStr::parse_from_str("macro|archive@example.invalid")
                .unwrap();
        let mut changed = raw.to_vec();
        changed[0] = b'X';
        assert!(matches!(
            service
                .upload(&actor, input.id, "one", changed, ImportReceiptKind::Item)
                .await,
            Err(ImportError::Integrity)
        ));

        let replay = service
            .upload(
                &actor,
                input.id,
                "one",
                raw.to_vec(),
                ImportReceiptKind::Item,
            )
            .await
            .unwrap();
        let ImportUploadReceipt::Item(replay) = replay else {
            panic!("expected a compact replay");
        };
        assert_eq!(replay.job_state, ImportState::Cancelled);
        assert_eq!(replay.item.message_id, Some(message_id));
        assert!(replay.item.deleted);
        assert_eq!(replay.item.entry, input.entries[0]);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn archive_parsing_leaves_the_async_executor_responsive_and_bounds_in_flight_uploads() {
        use sha2::{Digest, Sha256};
        use std::sync::{Arc, Condvar, Mutex};
        let raw = b"Subject: archived\r\n\r\nbody";
        let mut input = manifest();
        input.entries[0].size = raw.len() as u64;
        input.entries[0].sha256 = format!("{:x}", Sha256::digest(raw));
        let job = ImportJob {
            id: input.id,
            target_link_id: input.target_link_id,
            state: ImportState::Running,
            entries: vec![ImportItem {
                entry: input.entries[0].clone(),
                state: ImportItemState::Pending,
                message_id: None,
                thread_id: None,
                deleted: false,
                already_present: false,
                rollback: None,
                error: None,
            }],
            counts: ImportCounts {
                total: 1,
                pending: 1,
                total_bytes: raw.len() as u64,
                ..Default::default()
            },
            fallback_received_at: input.fallback_received_at,
            source: None,
            rolled_back_at: None,
            created_at: input.fallback_received_at,
            updated_at: input.fallback_received_at,
        };
        let (started, mut processing) = tokio::sync::mpsc::unbounded_channel();
        let release = ParsingRelease(Arc::new((Mutex::new(false), Condvar::new())));
        let service = Arc::new(MailImportService::new(
            ParsingRepository {
                job,
                allow_full_read: true,
            },
            ControlledImportParser {
                started,
                release: release.0.clone(),
            },
            UnusedImportStorage,
            UnusedImportRemovals,
        ));
        let actor =
            rox_user_id::user_id::RoxUserIdStr::parse_from_str("macro|archive@example.invalid")
                .unwrap();
        let mut uploads = Vec::new();
        for _ in 0..2 {
            let service = service.clone();
            let actor = actor.clone();
            uploads.push(tokio::spawn(async move {
                service
                    .upload(
                        &actor,
                        input.id,
                        "one",
                        raw.to_vec(),
                        ImportReceiptKind::Job,
                    )
                    .await
            }));
            tokio::time::timeout(std::time::Duration::from_secs(5), processing.recv())
                .await
                .unwrap()
                .unwrap();
        }
        let cancelled = uploads.remove(0);
        cancelled.abort();
        assert!(cancelled.await.unwrap_err().is_cancelled());
        // Cancelling the request must not admit another large MIME body while
        // its already-started blocking parser still holds the owned bytes.
        let refused = service
            .upload(
                &actor,
                input.id,
                "one",
                raw.to_vec(),
                ImportReceiptKind::Job,
            )
            .await;
        drop(release);
        assert!(matches!(refused, Err(ImportError::Busy)));
        for upload in uploads {
            assert!(matches!(
                upload.await.unwrap(),
                Err(ImportError::Invalid("fixture parser released"))
            ));
        }
    }
}

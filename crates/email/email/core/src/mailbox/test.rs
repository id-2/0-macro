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
        _: PollIntervals,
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
    fn source_positions_stop_at_the_first_gap() {
        let range = |folder: &str, uidvalidity, after_uid, last_uid| ImportSourceFolder {
            folder: folder.into(),
            uidvalidity,
            after_uid,
            last_uid,
        };
        assert_eq!(
            source_positions(vec![
                range("a", 7, 5, 9),
                range("a", 7, 0, 2),
                range("a", 7, 2, 4),
                range("a", 8, 0, 3),
                range("b", 7, 2, 6),
                range("c", 7, 0, 0),
                range("c", 7, 0, 3),
            ]),
            [range("a", 7, 0, 4), range("a", 8, 0, 3), range("c", 7, 0, 3)],
            "a rolled-back middle range holds the cursor back; a range without a start is skipped"
        );
    }

    #[test]
    fn source_cursor_is_bounded_and_opaque() {
        let mut input = manifest();
        input.source = Some(ImportSource {
            key: "a".repeat(64),
            folders: vec![ImportSourceFolder {
                folder: "b".repeat(64),
                uidvalidity: 7,
                last_uid: 0,
                after_uid: 0,
            }],
        });
        assert!(validate_manifest(&input).is_ok());
        input.source.as_mut().unwrap().folders[0].after_uid = 1;
        assert!(matches!(
            validate_manifest(&input),
            Err(ImportError::Invalid(_))
        ));
        input.source.as_mut().unwrap().folders[0].after_uid = 0;
        let source = input.source.as_mut().unwrap();
        source.folders.push(source.folders[0].clone());
        assert!(matches!(
            validate_manifest(&input),
            Err(ImportError::Invalid(_))
        ));
        let source = input.source.as_mut().unwrap();
        source.folders.pop();
        source.folders[0].uidvalidity = 0;
        assert!(matches!(
            validate_manifest(&input),
            Err(ImportError::Invalid(_))
        ));
        let source = input.source.as_mut().unwrap();
        source.folders[0].uidvalidity = 7;
        source.key = "INBOX/Sent".into();
        assert!(matches!(
            validate_manifest(&input),
            Err(ImportError::Invalid(_))
        ));
        // A one-off archive keeps its legacy manifest bytes.
        let legacy = manifest();
        assert!(
            !serde_json::to_value(&legacy)
                .unwrap()
                .as_object()
                .unwrap()
                .contains_key("source")
        );
    }
    #[test]
    fn rollback_removes_only_unchanged_messages_and_repeats_as_a_no_op() {
        let mut entry = manifest().entries.remove(0);
        entry.folders = vec!["Inbox".into(), "Archive/2024".into()];
        let unchanged = RollbackFacts {
            exists: true,
            labels: vec!["INBOX".into(), "Archive/2024".into(), "UNREAD".into()],
            is_starred: false,
            alone_in_thread: true,
            replied_to: false,
            thread_filed: false,
        };
        assert_eq!(
            rollback_outcome(&entry, &unchanged),
            ImportRollbackOutcome::Removed,
            "reading the message is not a change"
        );
        for changed in [
            RollbackFacts {
                labels: vec!["Archive/2024".into()],
                ..unchanged.clone()
            },
            RollbackFacts {
                labels: vec!["INBOX".into(), "Archive/2024".into(), "Work".into()],
                ..unchanged.clone()
            },
            RollbackFacts {
                is_starred: true,
                ..unchanged.clone()
            },
            RollbackFacts {
                alone_in_thread: false,
                ..unchanged.clone()
            },
            RollbackFacts {
                replied_to: true,
                ..unchanged.clone()
            },
            RollbackFacts {
                thread_filed: true,
                ..unchanged.clone()
            },
        ] {
            assert_eq!(
                rollback_outcome(&entry, &changed),
                ImportRollbackOutcome::KeptChanged
            );
        }
        assert_eq!(
            rollback_outcome(&entry, &RollbackFacts::default()),
            ImportRollbackOutcome::AlreadyDeleted
        );
        for state in [
            ImportState::Planned,
            ImportState::Running,
            ImportState::Paused,
        ] {
            assert!(matches!(
                rollback_state(state),
                Err(ImportError::Conflict(_))
            ));
        }
        assert!(!rollback_state(ImportState::Completed).unwrap());
        assert!(!rollback_state(ImportState::Cancelled).unwrap());
        assert!(rollback_state(ImportState::RolledBack).unwrap());
        assert!(matches!(
            transition(ImportState::RolledBack, ImportAction::Start),
            Err(ImportError::Conflict(_))
        ));
        let kept = Uuid::now_v7();
        let report = rollback_report(
            Uuid::now_v7(),
            ImportState::RolledBack,
            false,
            [
                ("a", Some(Uuid::now_v7()), ImportRollbackOutcome::Removed),
                ("b", Some(kept), ImportRollbackOutcome::KeptChanged),
                ("c", Some(Uuid::now_v7()), ImportRollbackOutcome::KeptDuplicate),
                ("d", Some(Uuid::now_v7()), ImportRollbackOutcome::AlreadyDeleted),
            ],
        );
        assert_eq!(
            (report.removed, report.duplicates, report.already_deleted),
            (1, 1, 1)
        );
        assert_eq!(
            report.kept,
            [ImportRollbackKept {
                key: "b".into(),
                message_id: kept
            }]
        );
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

    impl ImportRepository for ParsingRepository {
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
        async fn source_cursor(
            &self,
            _: &rox_user_id::user_id::RoxUserIdStr<'static>,
            _: Uuid,
            _: &str,
        ) -> Result<ImportSourceCursor, ImportError> {
            Err(ImportError::Infrastructure)
        }
        async fn rollback(
            &self,
            _: &rox_user_id::user_id::RoxUserIdStr<'static>,
            _: Uuid,
            _: bool,
        ) -> Result<ImportRollbackReport, ImportError> {
            Err(ImportError::Infrastructure)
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
                duplicate: false,
                rollback: None,
                error: None,
            }],
            counts: ImportCounts::default(),
            fallback_received_at: input.fallback_received_at,
            source: None,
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
                duplicate: false,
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

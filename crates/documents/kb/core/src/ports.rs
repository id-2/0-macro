//! Domain ports defining repository, content-addressed blob storage, embedding,
//! and application service boundaries.

use chrono::{DateTime, Utc};
use std::future::Future;
#[cfg(any(test, feature = "testing"))]
use std::{
    collections::HashMap,
    sync::{
        Arc, RwLock,
        atomic::{AtomicUsize, Ordering},
    },
};
use uuid::Uuid;

use super::{
    classify::ClassifyInput,
    models::{
        CreateKbDatabaseCommand, CreateKbGroupCommand, CreateKbRecordCommand,
        CreateKbReplicantCommand, CreateKbSmartGroupCommand, CreateKbSmartRuleCommand,
        ExtractedPayload, KbBlobPayload, KbBootstrapResponse, KbClassifyResponse, KbDatabase,
        KbError, KbGroup, KbRecordBlobMeta, KbRecordDetail, KbRecordSummary, KbSearchQuery,
        KbSearchResult, KbSmartGroup, KbSmartGroupRunResult, KbSmartRule, KbSmartRuleRun,
        KbSmartRuleRunResult, KbSmartRuleTrigger, KbTag, KbTagCount, KbTriggeredSmartRules,
        UpdateKbRecordCommand, UpdateKbRecordTagsCommand, UpdateKbSmartGroupCommand,
        UpdateKbSmartRuleCommand,
    },
};

/// Hexagonal content-addressed raw file blob storage port (`kb/blobs/<sha256>`).
pub trait KbBlobStore: Send + Sync + 'static {
    /// Persist `bytes` under content-addressed `key` (`kb/blobs/<sha256>`).
    ///
    /// Implementations deduplicate identical keys so repeated uploads of the same
    /// SHA-256 digest do not duplicate stored objects.
    fn put_blob(
        &self,
        key: &str,
        content_type: &str,
        bytes: Vec<u8>,
    ) -> impl Future<Output = Result<(), KbError>> + Send;

    /// Read raw file bytes stored at `key`, returning `Ok(None)` when absent.
    fn get_blob(&self, key: &str) -> impl Future<Output = Result<Option<Vec<u8>>, KbError>> + Send;
}

#[cfg(any(test, feature = "testing"))]
#[derive(Debug, Clone)]
struct StoredInMemoryBlob {
    _content_type: String,
    bytes: Vec<u8>,
}

#[cfg(any(test, feature = "testing"))]
/// Content-addressed in-memory [`KbBlobStore`] adapter for tests and local/offline execution.
#[derive(Debug, Clone, Default)]
pub struct InMemoryKbBlobStore {
    blobs: Arc<RwLock<HashMap<String, StoredInMemoryBlob>>>,
    put_calls: Arc<AtomicUsize>,
    unique_writes: Arc<AtomicUsize>,
}

#[cfg(any(test, feature = "testing"))]
impl InMemoryKbBlobStore {
    /// Construct an empty in-memory blob store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of unique content-addressed blobs currently stored.
    pub fn unique_blob_count(&self) -> usize {
        self.blobs.read().map_or(0, |m| m.len())
    }

    /// Total number of `put_blob` calls received.
    pub fn put_call_count(&self) -> usize {
        self.put_calls.load(Ordering::SeqCst)
    }

    /// Number of actual new blob writes performed (excluding deduplicated hits).
    pub fn unique_write_count(&self) -> usize {
        self.unique_writes.load(Ordering::SeqCst)
    }
}

#[cfg(any(test, feature = "testing"))]
impl KbBlobStore for InMemoryKbBlobStore {
    async fn put_blob(&self, key: &str, content_type: &str, bytes: Vec<u8>) -> Result<(), KbError> {
        self.put_calls.fetch_add(1, Ordering::SeqCst);
        let mut guard = self
            .blobs
            .write()
            .map_err(|_| KbError::Internal(anyhow::anyhow!("blob store lock poisoned")))?;
        if !guard.contains_key(key) {
            guard.insert(
                key.to_string(),
                StoredInMemoryBlob {
                    _content_type: content_type.to_string(),
                    bytes,
                },
            );
            self.unique_writes.fetch_add(1, Ordering::SeqCst);
        }
        Ok(())
    }

    async fn get_blob(&self, key: &str) -> Result<Option<Vec<u8>>, KbError> {
        let guard = self
            .blobs
            .read()
            .map_err(|_| KbError::Internal(anyhow::anyhow!("blob store lock poisoned")))?;
        Ok(guard.get(key).map(|entry| entry.bytes.clone()))
    }
}

/// Hexagonal 1536-dimensional text embedding port.
pub trait KbEmbedder: Send + Sync + 'static {
    /// Compute a 1536-dim embedding vector for `input`, returning `Ok(None)` when
    /// unconfigured or offline so local execution degrades cleanly to lexical search.
    fn embed(&self, input: &str) -> impl Future<Output = Result<Option<Vec<f32>>, KbError>> + Send;
}

#[cfg(any(test, feature = "testing"))]
/// No-op [`KbEmbedder`] returning `Ok(None)`, for tests without an embedding provider.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoopKbEmbedder;

#[cfg(any(test, feature = "testing"))]
impl KbEmbedder for NoopKbEmbedder {
    async fn embed(&self, _input: &str) -> Result<Option<Vec<f32>>, KbError> {
        Ok(None)
    }
}

/// Starts the routines that Smart Rules name in `run_routine` actions.
pub trait KbRoutineRunner: Send + Sync + 'static {
    /// Start `routine_id` now as `owner` (a Rox user ID), outside its schedule.
    fn run_routine(
        &self,
        owner: &str,
        routine_id: Uuid,
    ) -> impl Future<Output = Result<(), KbError>> + Send;
}

#[cfg(any(test, feature = "testing"))]
/// In-memory [`KbRoutineRunner`] that records every start, for tests without a scheduler.
#[derive(Debug, Clone, Default)]
pub struct InMemoryKbRoutineRunner {
    started: Arc<RwLock<Vec<(String, Uuid)>>>,
}

#[cfg(any(test, feature = "testing"))]
impl InMemoryKbRoutineRunner {
    /// `(owner, routine id)` pairs started so far, in order.
    pub fn started(&self) -> Vec<(String, Uuid)> {
        self.started
            .read()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }
}

#[cfg(any(test, feature = "testing"))]
impl KbRoutineRunner for InMemoryKbRoutineRunner {
    async fn run_routine(&self, owner: &str, routine_id: Uuid) -> Result<(), KbError> {
        self.started
            .write()
            .map_err(|_| KbError::Internal(anyhow::anyhow!("routine runner lock poisoned")))?
            .push((owner.to_owned(), routine_id));
        Ok(())
    }
}

/// A `"Project"` folder that a Knowledge Base write created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KbFolderCreated {
    /// The folder's `"Project"."id"`.
    pub project_id: String,
    /// Rox user ID that owns the folder.
    pub owner_user_id: String,
    /// The folder's name.
    pub name: String,
    /// The folder it sits in, `None` for a database's root.
    pub parent_project_id: Option<String>,
    /// When it was created.
    pub created_at: DateTime<Utc>,
}

/// Tells the rest of the app about folders the Knowledge Base creates, as the
/// folder service does for its own: search indexes a folder only when told.
pub trait KbFolderEvents: Send + Sync + 'static {
    /// Announce a committed folder. A failure is logged, never returned: the
    /// folder exists either way.
    fn folder_created(&self, folder: KbFolderCreated);
}

/// Persistence boundary implemented by the PostgreSQL adapter.
pub trait KbRepository: Send + Sync + 'static {
    /// Idempotently bootstrap the caller's default Inbox KB and return workspace state.
    fn bootstrap(
        &self,
        user_id: &str,
    ) -> impl Future<Output = Result<KbBootstrapResponse, KbError>> + Send;

    /// Create the caller's default Inbox KB unless it exists. Returns it only
    /// when this call created it.
    fn ensure_default_inbox(
        &self,
        user_id: &str,
    ) -> impl Future<Output = Result<Option<KbDatabase>, KbError>> + Send;

    /// Create a personal or team KB database with a root `"Project"`.
    fn create_database(
        &self,
        user_id: &str,
        cmd: &CreateKbDatabaseCommand,
    ) -> impl Future<Output = Result<KbDatabase, KbError>> + Send;

    /// Create a nested Group `"Project"` under a KB database or parent group.
    fn create_group(
        &self,
        user_id: &str,
        cmd: &CreateKbGroupCommand,
    ) -> impl Future<Output = Result<KbGroup, KbError>> + Send;

    /// Persist a captured KB record, blob location, extracted text, tags, and `@link` mentions.
    fn create_record(
        &self,
        user_id: &str,
        cmd: &CreateKbRecordCommand,
        extracted: &ExtractedPayload,
    ) -> impl Future<Output = Result<KbRecordSummary, KbError>> + Send;

    /// Fetch full record detail, tags, replicants, bidirectional `@links`, and `See Also` items.
    fn get_record(
        &self,
        user_id: &str,
        document_id: &str,
    ) -> impl Future<Output = Result<KbRecordDetail, KbError>> + Send;

    /// Fetch ACL-checked blob metadata for streaming/downloading a record's raw file.
    fn get_record_blob_meta(
        &self,
        user_id: &str,
        document_id: &str,
    ) -> impl Future<Output = Result<KbRecordBlobMeta, KbError>> + Send;

    /// Rename, move to a Group, change inbox state, or update extracted text and embedding.
    fn update_record(
        &self,
        user_id: &str,
        document_id: &str,
        cmd: &UpdateKbRecordCommand,
        mentioned_document_ids: Option<&[String]>,
        embedding: Option<&[f32]>,
        content_location: Option<&str>,
    ) -> impl Future<Output = Result<KbRecordDetail, KbError>> + Send;

    /// Add/remove/set tags on a KB record using `properties` Tag Sets.
    fn update_record_tags(
        &self,
        user_id: &str,
        document_id: &str,
        cmd: &UpdateKbRecordTagsCommand,
    ) -> impl Future<Output = Result<Vec<KbTag>, KbError>> + Send;

    /// Replicate a KB record into another Group in the same KB database.
    fn add_replicant(
        &self,
        user_id: &str,
        document_id: &str,
        group_id: &str,
    ) -> impl Future<Output = Result<KbRecordDetail, KbError>> + Send;

    /// Remove a Replicant membership from a KB record.
    fn remove_replicant(
        &self,
        user_id: &str,
        document_id: &str,
        group_id: &str,
    ) -> impl Future<Output = Result<KbRecordDetail, KbError>> + Send;

    /// Load candidate Groups, peer records, and tags in a record's database for Classify scoring.
    fn load_classify_input(
        &self,
        user_id: &str,
        document_id: &str,
    ) -> impl Future<Output = Result<ClassifyInput, KbError>> + Send;

    /// List all tags applied across accessible KB records (optionally scoped to `database_id`) with counts.
    fn list_tags(
        &self,
        user_id: &str,
        database_id: Option<Uuid>,
    ) -> impl Future<Output = Result<Vec<KbTagCount>, KbError>> + Send;

    /// Execute full-text + metadata + optional vector search in one SQL query.
    fn search(
        &self,
        user_id: &str,
        query: &KbSearchQuery,
    ) -> impl Future<Output = Result<KbSearchResult, KbError>> + Send;

    /// Create a Smart Group persisted in `saved_view`.
    fn create_smart_group(
        &self,
        user_id: &str,
        cmd: &CreateKbSmartGroupCommand,
    ) -> impl Future<Output = Result<KbSmartGroup, KbError>> + Send;

    /// Update an owner's Smart Group in `saved_view`.
    fn update_smart_group(
        &self,
        user_id: &str,
        smart_group_id: Uuid,
        cmd: &UpdateKbSmartGroupCommand,
    ) -> impl Future<Output = Result<KbSmartGroup, KbError>> + Send;

    /// Delete an owner's Smart Group.
    fn delete_smart_group(
        &self,
        user_id: &str,
        smart_group_id: Uuid,
    ) -> impl Future<Output = Result<(), KbError>> + Send;

    /// Execute a Smart Group query in one SQL query.
    ///
    /// When `limit` is `None`, the Smart Group's stored limit is used (which defaults to `25`).
    fn run_smart_group(
        &self,
        user_id: &str,
        smart_group_id: Uuid,
        limit: Option<i64>,
        cursor: Option<&str>,
    ) -> impl Future<Output = Result<KbSmartGroupRunResult, KbError>> + Send;

    /// List Smart Rules defined on an accessible KB database.
    fn list_smart_rules(
        &self,
        user_id: &str,
        database_id: Uuid,
    ) -> impl Future<Output = Result<Vec<KbSmartRule>, KbError>> + Send;

    /// Create a Smart Rule on a KB database.
    fn create_smart_rule(
        &self,
        user_id: &str,
        cmd: &CreateKbSmartRuleCommand,
    ) -> impl Future<Output = Result<KbSmartRule, KbError>> + Send;

    /// Update an existing Smart Rule.
    fn update_smart_rule(
        &self,
        user_id: &str,
        rule_id: Uuid,
        cmd: &UpdateKbSmartRuleCommand,
    ) -> impl Future<Output = Result<KbSmartRule, KbError>> + Send;

    /// Delete a Smart Rule.
    fn delete_smart_rule(
        &self,
        user_id: &str,
        rule_id: Uuid,
    ) -> impl Future<Output = Result<(), KbError>> + Send;

    /// Execute a single Smart Rule across all accessible records in its database.
    fn run_smart_rule(
        &self,
        user_id: &str,
        rule_id: Uuid,
    ) -> impl Future<Output = Result<KbSmartRuleRun, KbError>> + Send;

    /// Whether `user_id` can edit the live database, as Smart Rule changes require.
    fn can_edit_database(
        &self,
        user_id: &str,
        database_id: Uuid,
    ) -> impl Future<Output = Result<bool, KbError>> + Send;

    /// Claim up to `limit` enabled `scheduled` Smart Rules that are due, moving each
    /// one's next run a full interval ahead so no other replica claims it, and return
    /// `(rule id, creator user id)` pairs to run.
    fn claim_due_scheduled_smart_rules(
        &self,
        limit: i64,
    ) -> impl Future<Output = Result<Vec<(Uuid, String)>, KbError>> + Send;

    /// Evaluate enabled Smart Rules matching `trigger` against a single target record.
    fn evaluate_triggered_smart_rules(
        &self,
        user_id: &str,
        document_id: &str,
        trigger: KbSmartRuleTrigger,
    ) -> impl Future<Output = Result<KbTriggeredSmartRules, KbError>> + Send;
}

/// Application service boundary called by HTTP and MCP inbound adapters.
pub trait KbService: Send + Sync + 'static {
    /// Idempotently bootstrap caller's default Inbox KB and return workspace state.
    fn bootstrap(
        &self,
        user_id: &str,
    ) -> impl Future<Output = Result<KbBootstrapResponse, KbError>> + Send;

    /// Create a personal or team KB database.
    fn create_database(
        &self,
        user_id: &str,
        cmd: CreateKbDatabaseCommand,
    ) -> impl Future<Output = Result<KbDatabase, KbError>> + Send;

    /// Create a Group folder under a KB database or parent group.
    fn create_group(
        &self,
        user_id: &str,
        cmd: CreateKbGroupCommand,
    ) -> impl Future<Output = Result<KbGroup, KbError>> + Send;

    /// Capture a file, note, web clip, or forwarded email into KB Inbox/Group.
    fn create_record(
        &self,
        user_id: &str,
        cmd: CreateKbRecordCommand,
    ) -> impl Future<Output = Result<KbRecordSummary, KbError>> + Send;

    /// Fetch a KB record by raw ID or `rox://kb/<id>` URI.
    fn get_record(
        &self,
        user_id: &str,
        id_or_uri: &str,
    ) -> impl Future<Output = Result<KbRecordDetail, KbError>> + Send;

    /// Fetch raw file blob bytes and MIME metadata for inline preview or download.
    fn get_record_blob(
        &self,
        user_id: &str,
        id_or_uri: &str,
    ) -> impl Future<Output = Result<KbBlobPayload, KbError>> + Send;

    /// Move, rename, or update a KB record.
    fn update_record(
        &self,
        user_id: &str,
        id_or_uri: &str,
        cmd: UpdateKbRecordCommand,
    ) -> impl Future<Output = Result<KbRecordDetail, KbError>> + Send;

    /// Add or remove tags on a KB record.
    fn update_record_tags(
        &self,
        user_id: &str,
        id_or_uri: &str,
        cmd: UpdateKbRecordTagsCommand,
    ) -> impl Future<Output = Result<Vec<KbTag>, KbError>> + Send;

    /// Replicate a KB record into another Group in the same KB database.
    fn add_replicant(
        &self,
        user_id: &str,
        id_or_uri: &str,
        cmd: CreateKbReplicantCommand,
    ) -> impl Future<Output = Result<KbRecordDetail, KbError>> + Send;

    /// Remove a Replicant membership from a KB record.
    fn remove_replicant(
        &self,
        user_id: &str,
        id_or_uri: &str,
        group_id: &str,
    ) -> impl Future<Output = Result<KbRecordDetail, KbError>> + Send;

    /// Compute ranked destination Group and Tag suggestions for a KB record.
    fn classify_record(
        &self,
        user_id: &str,
        id_or_uri: &str,
    ) -> impl Future<Output = Result<KbClassifyResponse, KbError>> + Send;

    /// List all tags applied across accessible KB records (optionally scoped to a database) with counts.
    fn list_tags(
        &self,
        user_id: &str,
        database_id: Option<Uuid>,
    ) -> impl Future<Output = Result<Vec<KbTagCount>, KbError>> + Send;

    /// Search KB records with explicit `rank`.
    fn search(
        &self,
        user_id: &str,
        query: KbSearchQuery,
    ) -> impl Future<Output = Result<KbSearchResult, KbError>> + Send;

    /// Create a Smart Group.
    fn create_smart_group(
        &self,
        user_id: &str,
        cmd: CreateKbSmartGroupCommand,
    ) -> impl Future<Output = Result<KbSmartGroup, KbError>> + Send;

    /// Update a Smart Group.
    fn update_smart_group(
        &self,
        user_id: &str,
        smart_group_id: Uuid,
        cmd: UpdateKbSmartGroupCommand,
    ) -> impl Future<Output = Result<KbSmartGroup, KbError>> + Send;

    /// Delete a Smart Group.
    fn delete_smart_group(
        &self,
        user_id: &str,
        smart_group_id: Uuid,
    ) -> impl Future<Output = Result<(), KbError>> + Send;

    /// Run a Smart Group.
    fn run_smart_group(
        &self,
        user_id: &str,
        smart_group_id: Uuid,
        limit: Option<i64>,
        cursor: Option<&str>,
    ) -> impl Future<Output = Result<KbSmartGroupRunResult, KbError>> + Send;

    /// List Smart Rules defined on an accessible KB database.
    fn list_smart_rules(
        &self,
        user_id: &str,
        database_id: Uuid,
    ) -> impl Future<Output = Result<Vec<KbSmartRule>, KbError>> + Send;

    /// Create a Smart Rule on a KB database.
    fn create_smart_rule(
        &self,
        user_id: &str,
        cmd: CreateKbSmartRuleCommand,
    ) -> impl Future<Output = Result<KbSmartRule, KbError>> + Send;

    /// Update an existing Smart Rule.
    fn update_smart_rule(
        &self,
        user_id: &str,
        rule_id: Uuid,
        cmd: UpdateKbSmartRuleCommand,
    ) -> impl Future<Output = Result<KbSmartRule, KbError>> + Send;

    /// Delete a Smart Rule.
    fn delete_smart_rule(
        &self,
        user_id: &str,
        rule_id: Uuid,
    ) -> impl Future<Output = Result<(), KbError>> + Send;

    /// Execute a Smart Rule manually across its database.
    fn run_smart_rule(
        &self,
        user_id: &str,
        rule_id: Uuid,
    ) -> impl Future<Output = Result<KbSmartRuleRunResult, KbError>> + Send;

    /// Run every due `scheduled` Smart Rule as its creator, returning how many ran.
    ///
    /// A rule that fails is logged and skipped; it runs again at its next interval.
    fn run_due_scheduled_smart_rules(&self) -> impl Future<Output = Result<usize, KbError>> + Send;
}

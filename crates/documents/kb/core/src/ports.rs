//! Domain ports defining repository and service boundaries.

use std::future::Future;
use uuid::Uuid;

use super::models::{
    CreateKbDatabaseCommand, CreateKbGroupCommand, CreateKbRecordCommand,
    CreateKbSmartGroupCommand, ExtractedPayload, KbBootstrapResponse, KbDatabase, KbError, KbGroup,
    KbRecordDetail, KbRecordSummary, KbSearchQuery, KbSearchResult, KbSmartGroup,
    KbSmartGroupRunResult, KbTag, UpdateKbRecordCommand, UpdateKbRecordTagsCommand,
    UpdateKbSmartGroupCommand,
};

/// Persistence boundary implemented by the PostgreSQL adapter.
pub trait KbRepository: Send + Sync + 'static {
    /// Idempotently bootstrap the caller's default Inbox KB and return workspace state.
    fn bootstrap(
        &self,
        user_id: &str,
    ) -> impl Future<Output = Result<KbBootstrapResponse, KbError>> + Send;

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

    /// Persist a captured KB record, extracted text, tags, and `@link` mentions.
    fn create_record(
        &self,
        user_id: &str,
        cmd: &CreateKbRecordCommand,
        extracted: &ExtractedPayload,
    ) -> impl Future<Output = Result<KbRecordSummary, KbError>> + Send;

    /// Fetch full record detail, tags, bidirectional `@links`, and `See Also` items.
    fn get_record(
        &self,
        user_id: &str,
        document_id: &str,
    ) -> impl Future<Output = Result<KbRecordDetail, KbError>> + Send;

    /// Rename, move to a Group, change inbox state, or update extracted text.
    fn update_record(
        &self,
        user_id: &str,
        document_id: &str,
        cmd: &UpdateKbRecordCommand,
        mentioned_document_ids: Option<&[String]>,
    ) -> impl Future<Output = Result<KbRecordDetail, KbError>> + Send;

    /// Add/remove/set tags on a KB record using `properties` Tag Sets.
    fn update_record_tags(
        &self,
        user_id: &str,
        document_id: &str,
        cmd: &UpdateKbRecordTagsCommand,
    ) -> impl Future<Output = Result<Vec<KbTag>, KbError>> + Send;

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
}

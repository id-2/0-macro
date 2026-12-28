//! Domain service implementation for Knowledge Base.

#[cfg(test)]
mod test;

use std::sync::Arc;

use uuid::Uuid;

use super::{
    classify::rank_classify_candidates,
    extractor::{build_snippet, extract_document_mentions, extract_payload, sha256_hex},
    models::{
        CreateKbDatabaseCommand, CreateKbGroupCommand, CreateKbRecordCommand,
        CreateKbReplicantCommand, CreateKbSmartGroupCommand, CreateKbSmartRuleCommand,
        DEFAULT_KB_LIMIT, KB_EMBEDDING_DIMS, KbBlobPayload, KbBootstrapResponse,
        KbClassifyResponse, KbDatabase, KbError, KbGroup, KbRecordDetail, KbRecordSummary,
        KbSearchQuery, KbSearchResult, KbSmartGroup, KbSmartGroupPredicate, KbSmartGroupRunResult,
        KbSmartRule, KbSmartRuleAction, KbSmartRuleRun, KbSmartRuleRunResult, KbSmartRuleTrigger,
        KbTag, KbTagCount, MAX_KB_LIMIT, MAX_KB_PAYLOAD_BYTES, MAX_KB_SMART_RULE_ACTIONS,
        MAX_KB_TAG_BATCH, UpdateKbRecordCommand, UpdateKbRecordTagsCommand,
        UpdateKbSmartGroupCommand, UpdateKbSmartRuleCommand, kb_blob_key, parse_kb_record_id,
        resolve_smart_rule_interval,
    },
    ports::{
        KbBlobStore, KbEmbedder, KbFolderCreated, KbFolderEvents, KbRepository, KbRoutineRunner,
        KbService,
    },
};

/// Domain service orchestrating Knowledge Base validation, extraction, blob deduplication,
/// embeddings, Replicants, Classify, Smart Rules, and repository calls.
#[derive(Clone)]
pub struct KbServiceImpl<R, B, E, X> {
    repo: R,
    blob_store: B,
    embedder: E,
    routine_runner: X,
    folder_events: Option<Arc<dyn KbFolderEvents>>,
}

#[cfg(any(test, feature = "testing"))]
impl<R>
    KbServiceImpl<
        R,
        crate::ports::InMemoryKbBlobStore,
        crate::ports::NoopKbEmbedder,
        crate::ports::InMemoryKbRoutineRunner,
    >
{
    /// Test service backed by `repo`, an in-memory blob store, no embeddings, and an
    /// in-memory routine runner.
    pub fn in_memory(repo: R) -> Self {
        Self {
            repo,
            blob_store: crate::ports::InMemoryKbBlobStore::new(),
            embedder: crate::ports::NoopKbEmbedder,
            routine_runner: crate::ports::InMemoryKbRoutineRunner::default(),
            folder_events: None,
        }
    }
}

impl<R, B, E, X> KbServiceImpl<R, B, E, X> {
    /// Construct a new domain service with explicit repository, blob store, embedder, and
    /// routine runner adapters.
    pub fn with_adapters(repo: R, blob_store: B, embedder: E, routine_runner: X) -> Self {
        Self {
            repo,
            blob_store,
            embedder,
            routine_runner,
            folder_events: None,
        }
    }

    /// Announce created folders through the host's shared broker.
    pub fn with_folder_events(mut self, events: Arc<dyn KbFolderEvents>) -> Self {
        self.folder_events = Some(events);
        self
    }

    fn announce_database_folder(&self, database: &KbDatabase) {
        if let Some(events) = &self.folder_events {
            events.folder_created(KbFolderCreated {
                project_id: database.root_project_id.clone(),
                owner_user_id: database.user_id.clone(),
                name: database.name.clone(),
                parent_project_id: None,
                created_at: database.created_at,
            });
        }
    }
}

impl<R: KbRepository, B, E, X> KbServiceImpl<R, B, E, X> {
    /// Create the caller's Inbox if it is missing, and announce its folder.
    async fn ensure_default_inbox(&self, user_id: &str) -> Result<(), KbError> {
        if let Some(inbox) = self.repo.ensure_default_inbox(user_id).await? {
            self.announce_database_folder(&inbox);
        }
        Ok(())
    }
}

impl<R: KbRepository, B, E, X: KbRoutineRunner> KbServiceImpl<R, B, E, X> {
    /// Start every routine `rule` names, as the rule's creator. A routine that fails to
    /// start is logged and reported; the record actions already applied stay applied.
    async fn start_rule_routines(&self, rule: &KbSmartRule) -> (Vec<Uuid>, Vec<Uuid>) {
        let mut started = Vec::new();
        let mut failed = Vec::new();
        let routine_ids: Vec<Uuid> = rule.routine_ids().collect();
        if routine_ids.is_empty() {
            return (started, failed);
        }
        // A routine runs as the rule's creator, who may have lost the database since.
        match self
            .repo
            .can_edit_database(&rule.created_by, rule.database_id)
            .await
        {
            Ok(true) => {}
            Ok(false) => {
                tracing::info!(
                    rule_id = %rule.id,
                    "kb smart rule creator can no longer edit the database; routines not started"
                );
                return (started, routine_ids);
            }
            Err(error) => {
                tracing::warn!(
                    rule_id = %rule.id,
                    error = %error,
                    "kb smart rule creator check failed; routines not started"
                );
                return (started, routine_ids);
            }
        }
        for routine_id in &routine_ids {
            match self
                .routine_runner
                .run_routine(&rule.created_by, *routine_id)
                .await
            {
                Ok(()) => started.push(*routine_id),
                Err(error) => {
                    tracing::warn!(
                        rule_id = %rule.id,
                        routine_id = %routine_id,
                        error = %error,
                        "kb smart rule routine failed to start"
                    );
                    failed.push(*routine_id);
                }
            }
        }
        (started, failed)
    }

    /// Run one Smart Rule over its database, then start its routines when it matched.
    ///
    /// Routines start before a failure is reported: the records it did handle may
    /// not match again, so a repeated run could never start them.
    async fn execute_smart_rule(
        &self,
        user_id: &str,
        rule_id: Uuid,
    ) -> Result<KbSmartRuleRunResult, KbError> {
        let KbSmartRuleRun {
            result: mut res,
            error,
        } = self.repo.run_smart_rule(user_id, rule_id).await?;
        if res.matched_count > 0 {
            // Anyone who edits the database may run the rule, but only its creator
            // may start their own routines by hand.
            if user_id == res.rule.created_by {
                (res.started_routine_ids, res.failed_routine_ids) =
                    self.start_rule_routines(&res.rule).await;
            } else {
                res.failed_routine_ids = res.rule.routine_ids().collect();
            }
        }
        error.map_or(Ok(res), Err)
    }

    /// Evaluate `trigger` rules against one record, start the routines of every rule that
    /// matched it, and report whether any action changed the record.
    ///
    /// The caller has already saved the record, so a rule that fails is logged: failing the
    /// request would make the caller save the record again.
    async fn evaluate_trigger(
        &self,
        user_id: &str,
        document_id: &str,
        trigger: KbSmartRuleTrigger,
    ) -> bool {
        let outcome = match self
            .repo
            .evaluate_triggered_smart_rules(user_id, document_id, trigger)
            .await
        {
            Ok(outcome) => outcome,
            Err(error) => {
                tracing::error!(
                    record_id = %document_id,
                    trigger = trigger.as_str(),
                    error = ?error,
                    "kb smart rules failed on a saved record"
                );
                return false;
            }
        };
        for rule in &outcome.matched_rules {
            self.start_rule_routines(rule).await;
        }
        outcome.modified
    }
}

/// Most scheduled Smart Rules one pass claims; the rest wait for the next pass.
const SCHEDULED_SMART_RULE_BATCH: i64 = 20;

fn clamp_limit(limit: Option<i64>) -> i64 {
    limit.unwrap_or(DEFAULT_KB_LIMIT).clamp(1, MAX_KB_LIMIT)
}

fn normalize_non_empty(value: &str, field: &str) -> Result<String, KbError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(KbError::BadRequest(format!("{field} must not be empty")));
    }
    Ok(trimmed.to_string())
}

fn validate_embedding(embedding: &[f32], field: &str) -> Result<(), KbError> {
    if embedding.len() != KB_EMBEDDING_DIMS {
        return Err(KbError::BadRequest(format!(
            "{field} must have exactly {KB_EMBEDDING_DIMS} dimensions"
        )));
    }
    if !embedding.iter().all(|v| v.is_finite()) {
        return Err(KbError::BadRequest(format!(
            "{field} must contain only finite floats"
        )));
    }
    Ok(())
}

fn sanitize_smart_rule_actions(actions: &mut Vec<KbSmartRuleAction>) -> Result<(), KbError> {
    if actions.is_empty() {
        return Err(KbError::BadRequest(
            "smart rule must define at least one action".into(),
        ));
    }
    if actions.len() > MAX_KB_SMART_RULE_ACTIONS {
        return Err(KbError::BadRequest(format!(
            "smart rule exceeds maximum of {MAX_KB_SMART_RULE_ACTIONS} actions"
        )));
    }
    for action in actions {
        match action {
            KbSmartRuleAction::AddTags { tags } => {
                *tags = tags
                    .drain(..)
                    .map(|t| t.trim().to_string())
                    .filter(|t| !t.is_empty())
                    .collect();
                if tags.is_empty() {
                    return Err(KbError::BadRequest(
                        "add_tags action requires at least one non-empty tag".into(),
                    ));
                }
                if tags.len() > MAX_KB_TAG_BATCH {
                    return Err(KbError::BadRequest(format!(
                        "add_tags action exceeds {MAX_KB_TAG_BATCH} tags"
                    )));
                }
            }
            KbSmartRuleAction::ReplicateToGroup { group_id }
            | KbSmartRuleAction::MoveToGroup { group_id } => {
                *group_id = normalize_non_empty(group_id, "groupId")?;
            }
            KbSmartRuleAction::RunRoutine { routine_id } => {
                if routine_id.is_nil() {
                    return Err(KbError::BadRequest(
                        "run_routine action requires a routineId".into(),
                    ));
                }
            }
        }
    }
    Ok(())
}

async fn try_embed<E: KbEmbedder>(embedder: &E, text: &str) -> Option<Vec<f32>> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    match embedder.embed(trimmed).await {
        Ok(Some(vec)) if vec.len() == KB_EMBEDDING_DIMS && vec.iter().all(|v| v.is_finite()) => {
            Some(vec)
        }
        Ok(Some(vec)) => {
            tracing::warn!(
                dims = vec.len(),
                "ignoring kb embedding with invalid dimensions or non-finite values"
            );
            None
        }
        Ok(None) => None,
        Err(err) => {
            tracing::warn!(error = %err, "kb embedder failed; falling back to lexical path");
            None
        }
    }
}

fn tokenize_search_input(raw_query: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    let mut in_quotes = false;
    let mut token_start: Option<usize> = None;

    for (idx, ch) in raw_query.char_indices() {
        if ch == '"' {
            in_quotes = !in_quotes;
            token_start.get_or_insert(idx);
        } else if ch.is_whitespace() && !in_quotes {
            if let Some(start) = token_start.take() {
                tokens.push(&raw_query[start..idx]);
            }
        } else {
            token_start.get_or_insert(idx);
        }
    }
    if let Some(start) = token_start {
        tokens.push(&raw_query[start..]);
    }
    tokens
}

fn strip_tag_value(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some(inner) = trimmed.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        return inner.trim();
    }
    if let Some(inner) = trimmed
        .strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
    {
        return inner.trim();
    }
    trimmed.trim_matches(|c: char| matches!(c, ',' | ';' | ')' | '('))
}

fn parse_search_query_tokens(raw_query: &str) -> (Option<String>, Vec<String>) {
    let mut parsed_tags: Vec<String> = Vec::new();
    let mut text_terms = Vec::new();
    for token in tokenize_search_input(raw_query) {
        if token
            .get(..4)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("tag:"))
        {
            let tag = strip_tag_value(&token[4..]);
            if !tag.is_empty() {
                let tag_lower = tag.to_lowercase();
                if !parsed_tags.iter().any(|t| t.to_lowercase() == tag_lower) {
                    parsed_tags.push(tag_lower);
                }
                continue;
            }
        }
        if text_terms.is_empty()
            && token
                .get(..3)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("kb:"))
        {
            let remainder = &token[3..];
            if !remainder.is_empty() {
                text_terms.push(remainder);
            }
            continue;
        }
        text_terms.push(token);
    }
    let clean_query = if text_terms.is_empty() {
        None
    } else {
        Some(text_terms.join(" "))
    };
    (clean_query, parsed_tags)
}

fn normalize_filter_fields(
    query: &mut Option<String>,
    file_types: &mut Vec<String>,
    tag_names: &mut Vec<String>,
    tag_option_ids: &[Uuid],
) -> Result<(), KbError> {
    *file_types = file_types
        .drain(..)
        .map(|ft| ft.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|ft| !ft.is_empty())
        .collect();
    if let Some(raw_q) = query.take() {
        let (clean_q, inline_tags) = parse_search_query_tokens(&raw_q);
        *query = clean_q;
        for t in inline_tags {
            let t_lower = t.to_lowercase();
            if !tag_names
                .iter()
                .any(|existing| existing.trim().to_lowercase() == t_lower)
            {
                tag_names.push(t);
            }
        }
    }
    if tag_names.len() > MAX_KB_TAG_BATCH || tag_option_ids.len() > MAX_KB_TAG_BATCH {
        return Err(KbError::BadRequest(format!(
            "too many tag filters in one request (max {MAX_KB_TAG_BATCH})"
        )));
    }
    Ok(())
}

fn normalize_smart_group_predicate(predicate: &mut KbSmartGroupPredicate) -> Result<(), KbError> {
    normalize_filter_fields(
        &mut predicate.query,
        &mut predicate.file_types,
        &mut predicate.tag_names,
        &predicate.tag_option_ids,
    )
}

fn summary_from_detail(detail: KbRecordDetail) -> KbRecordSummary {
    KbRecordSummary {
        id: detail.id,
        uri: detail.uri,
        kb_database_id: detail.kb_database_id,
        group_id: detail.group_id,
        group_name: detail.group_name,
        replicant_group_ids: detail.replicant_group_ids,
        is_replicant: detail.is_replicant,
        name: detail.name,
        file_type: detail.file_type,
        mime_type: detail.mime_type,
        uploaded: detail.uploaded,
        content_location: detail.content_location,
        inbox_state: detail.inbox_state,
        capture_source: detail.capture_source,
        source_url: detail.source_url,
        byte_size: detail.byte_size,
        snippet: build_snippet(&detail.extracted_text),
        rank: 1.0,
        tags: detail.tags,
        created_at: detail.created_at,
        updated_at: detail.updated_at,
    }
}

impl<R, B, E, X> KbService for KbServiceImpl<R, B, E, X>
where
    R: KbRepository,
    B: KbBlobStore,
    E: KbEmbedder,
    X: KbRoutineRunner,
{
    async fn bootstrap(&self, user_id: &str) -> Result<KbBootstrapResponse, KbError> {
        self.ensure_default_inbox(user_id).await?;
        self.repo.bootstrap(user_id).await
    }

    async fn create_database(
        &self,
        user_id: &str,
        mut cmd: CreateKbDatabaseCommand,
    ) -> Result<KbDatabase, KbError> {
        cmd.name = normalize_non_empty(&cmd.name, "database name")?;
        let db = self.repo.create_database(user_id, &cmd).await?;
        tracing::info!(
            action = "kb.database.create",
            database_id = %db.id,
            "created kb database"
        );
        self.announce_database_folder(&db);
        Ok(db)
    }

    async fn create_group(
        &self,
        user_id: &str,
        mut cmd: CreateKbGroupCommand,
    ) -> Result<KbGroup, KbError> {
        cmd.name = normalize_non_empty(&cmd.name, "group name")?;
        let group = self.repo.create_group(user_id, &cmd).await?;
        tracing::info!(
            action = "kb.group.create",
            database_id = %group.kb_database_id,
            group_id = %group.project_id,
            "created kb group"
        );
        if let Some(events) = &self.folder_events {
            events.folder_created(KbFolderCreated {
                project_id: group.project_id.clone(),
                owner_user_id: user_id.to_owned(),
                name: group.name.clone(),
                parent_project_id: group.parent_project_id.clone(),
                created_at: group.created_at,
            });
        }
        Ok(group)
    }

    async fn create_record(
        &self,
        user_id: &str,
        mut cmd: CreateKbRecordCommand,
    ) -> Result<KbRecordSummary, KbError> {
        if let Some(embedding) = &cmd.embedding {
            validate_embedding(embedding, "embedding")?;
        }
        if cmd.tags.len() > MAX_KB_TAG_BATCH {
            return Err(KbError::BadRequest(format!(
                "too many tags (max {MAX_KB_TAG_BATCH})"
            )));
        }

        let mut extracted = extract_payload(&cmd)?;

        if !extracted.raw_bytes.is_empty() {
            let blob_key = kb_blob_key(&extracted.content_sha256);
            self.blob_store
                .put_blob(&blob_key, &extracted.mime_type, extracted.raw_bytes.clone())
                .await?;
            extracted.content_location = Some(blob_key);
            extracted.uploaded = true;
        }

        if cmd.embedding.is_none() {
            let embed_input = format!("{}\n{}", extracted.name, extracted.extracted_text);
            cmd.embedding = try_embed(&self.embedder, &embed_input).await;
        }

        if cmd.database_id.is_none() && cmd.group_id.is_none() {
            self.ensure_default_inbox(user_id).await?;
        }
        let mut summary = self.repo.create_record(user_id, &cmd, &extracted).await?;

        if self
            .evaluate_trigger(user_id, &summary.id, KbSmartRuleTrigger::OnImport)
            .await
            && let Ok(refreshed) = self.repo.get_record(user_id, &summary.id).await
        {
            summary = summary_from_detail(refreshed);
        }

        tracing::info!(
            action = "kb.record.create",
            record_id = %summary.id,
            database_id = %summary.kb_database_id,
            capture_source = summary.capture_source.as_str(),
            uploaded = summary.uploaded,
            "captured kb record"
        );
        Ok(summary)
    }

    async fn get_record(&self, user_id: &str, id_or_uri: &str) -> Result<KbRecordDetail, KbError> {
        let document_id = parse_kb_record_id(id_or_uri)?;
        self.repo.get_record(user_id, &document_id).await
    }

    async fn get_record_blob(
        &self,
        user_id: &str,
        id_or_uri: &str,
    ) -> Result<KbBlobPayload, KbError> {
        let document_id = parse_kb_record_id(id_or_uri)?;
        let meta = self
            .repo
            .get_record_blob_meta(user_id, &document_id)
            .await?;
        let Some(key) = meta.content_location.as_deref() else {
            return Err(KbError::NotFound);
        };
        let bytes = self
            .blob_store
            .get_blob(key)
            .await?
            .ok_or(KbError::NotFound)?;
        Ok(KbBlobPayload {
            bytes,
            mime_type: meta.mime_type,
            file_name: meta.file_name,
            content_sha256: meta.content_sha256,
        })
    }

    async fn update_record(
        &self,
        user_id: &str,
        id_or_uri: &str,
        mut cmd: UpdateKbRecordCommand,
    ) -> Result<KbRecordDetail, KbError> {
        let document_id = parse_kb_record_id(id_or_uri)?;
        if let Some(name) = cmd.name.as_ref() {
            cmd.name = Some(normalize_non_empty(name, "record name")?);
        }
        if let Some(content) = cmd.content.as_ref()
            && content.len() > MAX_KB_PAYLOAD_BYTES
        {
            return Err(KbError::BadRequest(format!(
                "content exceeds {MAX_KB_PAYLOAD_BYTES} bytes limit"
            )));
        }

        let mut new_content_location: Option<String> = None;
        if let Some(content) = cmd.content.as_ref() {
            let bytes = content.as_bytes().to_vec();
            let sha = sha256_hex(&bytes);
            let key = kb_blob_key(&sha);
            self.blob_store
                .put_blob(&key, "text/markdown; charset=utf-8", bytes)
                .await?;
            new_content_location = Some(key);
        }

        let new_embedding = if cmd.name.is_some() || cmd.content.is_some() {
            // The embedding covers the name and the text, so an edit of one reads the other.
            let (name, text) = match (cmd.name.clone(), cmd.content.clone()) {
                (Some(name), Some(text)) => (name, text),
                (name, text) => {
                    let current = self.repo.get_record(user_id, &document_id).await?;
                    (
                        name.unwrap_or(current.name),
                        text.unwrap_or(current.extracted_text),
                    )
                }
            };
            try_embed(&self.embedder, &format!("{name}\n{text}")).await
        } else {
            None
        };

        let mentions = cmd.content.as_deref().map(extract_document_mentions);
        let detail = self
            .repo
            .update_record(
                user_id,
                &document_id,
                &cmd,
                mentions.as_deref(),
                new_embedding.as_deref(),
                new_content_location.as_deref(),
            )
            .await?;
        tracing::info!(
            action = "kb.record.update",
            record_id = %detail.id,
            database_id = %detail.kb_database_id,
            "updated kb record"
        );
        Ok(detail)
    }

    async fn update_record_tags(
        &self,
        user_id: &str,
        id_or_uri: &str,
        cmd: UpdateKbRecordTagsCommand,
    ) -> Result<Vec<KbTag>, KbError> {
        let document_id = parse_kb_record_id(id_or_uri)?;
        let option_count = cmd.set_option_ids.as_ref().map_or(0, Vec::len);
        if cmd.add.len() + cmd.remove.len() + option_count > MAX_KB_TAG_BATCH {
            return Err(KbError::BadRequest(format!(
                "too many tag operations in one request (max {MAX_KB_TAG_BATCH})"
            )));
        }
        let mut tags = self
            .repo
            .update_record_tags(user_id, &document_id, &cmd)
            .await?;

        if self
            .evaluate_trigger(user_id, &document_id, KbSmartRuleTrigger::OnTag)
            .await
            && let Ok(refreshed) = self.repo.get_record(user_id, &document_id).await
        {
            tags = refreshed.tags;
        }

        tracing::info!(
            action = "kb.record.tag",
            record_id = %document_id,
            "updated kb record tags"
        );
        Ok(tags)
    }

    async fn add_replicant(
        &self,
        user_id: &str,
        id_or_uri: &str,
        cmd: CreateKbReplicantCommand,
    ) -> Result<KbRecordDetail, KbError> {
        let document_id = parse_kb_record_id(id_or_uri)?;
        let group_id = normalize_non_empty(&cmd.group_id, "groupId")?;
        let detail = self
            .repo
            .add_replicant(user_id, &document_id, &group_id)
            .await?;
        tracing::info!(
            action = "kb.record.replicate",
            record_id = %detail.id,
            group_id = %group_id,
            "replicated kb record into group"
        );
        Ok(detail)
    }

    async fn remove_replicant(
        &self,
        user_id: &str,
        id_or_uri: &str,
        group_id: &str,
    ) -> Result<KbRecordDetail, KbError> {
        let document_id = parse_kb_record_id(id_or_uri)?;
        let clean_group_id = normalize_non_empty(group_id, "groupId")?;
        let detail = self
            .repo
            .remove_replicant(user_id, &document_id, &clean_group_id)
            .await?;
        tracing::info!(
            action = "kb.record.unreplicate",
            record_id = %detail.id,
            group_id = %clean_group_id,
            "removed kb record replicant"
        );
        Ok(detail)
    }

    async fn classify_record(
        &self,
        user_id: &str,
        id_or_uri: &str,
    ) -> Result<KbClassifyResponse, KbError> {
        let document_id = parse_kb_record_id(id_or_uri)?;
        let mut input = self.repo.load_classify_input(user_id, &document_id).await?;
        if input.embedding.is_none() {
            let embed_input = format!("{}\n{}", input.name, input.extracted_text);
            input.embedding = try_embed(&self.embedder, &embed_input).await;
        }
        Ok(rank_classify_candidates(&input))
    }

    async fn list_tags(
        &self,
        user_id: &str,
        database_id: Option<Uuid>,
    ) -> Result<Vec<KbTagCount>, KbError> {
        self.repo.list_tags(user_id, database_id).await
    }

    async fn search(
        &self,
        user_id: &str,
        mut query: KbSearchQuery,
    ) -> Result<KbSearchResult, KbError> {
        if let Some(embedding) = &query.query_embedding {
            validate_embedding(embedding, "queryEmbedding")?;
        }
        query.limit = Some(clamp_limit(query.limit));
        normalize_filter_fields(
            &mut query.query,
            &mut query.file_types,
            &mut query.tag_names,
            &query.tag_option_ids,
        )?;
        if query.query_embedding.is_none()
            && let Some(q_text) = query.query.as_deref()
        {
            query.query_embedding = try_embed(&self.embedder, q_text).await;
        }
        self.repo.search(user_id, &query).await
    }

    async fn create_smart_group(
        &self,
        user_id: &str,
        mut cmd: CreateKbSmartGroupCommand,
    ) -> Result<KbSmartGroup, KbError> {
        cmd.name = normalize_non_empty(&cmd.name, "smart group name")?;
        cmd.limit = Some(clamp_limit(cmd.limit));
        normalize_smart_group_predicate(&mut cmd.predicate)?;
        let sg = self.repo.create_smart_group(user_id, &cmd).await?;
        tracing::info!(
            action = "kb.smart_group.create",
            smart_group_id = %sg.id,
            "created kb smart group"
        );
        Ok(sg)
    }

    async fn update_smart_group(
        &self,
        user_id: &str,
        smart_group_id: Uuid,
        mut cmd: UpdateKbSmartGroupCommand,
    ) -> Result<KbSmartGroup, KbError> {
        if let Some(name) = cmd.name.as_ref() {
            cmd.name = Some(normalize_non_empty(name, "smart group name")?);
        }
        if let Some(limit) = cmd.limit {
            cmd.limit = Some(clamp_limit(Some(limit)));
        }
        if let Some(predicate) = cmd.predicate.as_mut() {
            normalize_smart_group_predicate(predicate)?;
        }
        self.repo
            .update_smart_group(user_id, smart_group_id, &cmd)
            .await
    }

    async fn delete_smart_group(&self, user_id: &str, smart_group_id: Uuid) -> Result<(), KbError> {
        self.repo.delete_smart_group(user_id, smart_group_id).await
    }

    async fn run_smart_group(
        &self,
        user_id: &str,
        smart_group_id: Uuid,
        limit: Option<i64>,
        cursor: Option<&str>,
    ) -> Result<KbSmartGroupRunResult, KbError> {
        self.repo
            .run_smart_group(
                user_id,
                smart_group_id,
                limit.map(|l| l.clamp(1, MAX_KB_LIMIT)),
                cursor,
            )
            .await
    }

    async fn list_smart_rules(
        &self,
        user_id: &str,
        database_id: Uuid,
    ) -> Result<Vec<KbSmartRule>, KbError> {
        self.repo.list_smart_rules(user_id, database_id).await
    }

    async fn create_smart_rule(
        &self,
        user_id: &str,
        mut cmd: CreateKbSmartRuleCommand,
    ) -> Result<KbSmartRule, KbError> {
        cmd.name = normalize_non_empty(&cmd.name, "smart rule name")?;
        cmd.filter_query = cmd.filter_query.trim().to_string();
        cmd.schedule_interval_minutes =
            resolve_smart_rule_interval(cmd.trigger_kind, cmd.schedule_interval_minutes, None)?;
        sanitize_smart_rule_actions(&mut cmd.actions)?;
        let rule = self.repo.create_smart_rule(user_id, &cmd).await?;
        tracing::info!(
            action = "kb.smart_rule.create",
            rule_id = %rule.id,
            database_id = %rule.database_id,
            trigger = rule.trigger_kind.as_str(),
            "created kb smart rule"
        );
        Ok(rule)
    }

    async fn update_smart_rule(
        &self,
        user_id: &str,
        rule_id: Uuid,
        mut cmd: UpdateKbSmartRuleCommand,
    ) -> Result<KbSmartRule, KbError> {
        if let Some(name) = cmd.name.as_ref() {
            cmd.name = Some(normalize_non_empty(name, "smart rule name")?);
        }
        if let Some(fq) = cmd.filter_query.as_mut() {
            *fq = fq.trim().to_string();
        }
        if let Some(actions) = cmd.actions.as_mut() {
            sanitize_smart_rule_actions(actions)?;
        }
        self.repo.update_smart_rule(user_id, rule_id, &cmd).await
    }

    async fn delete_smart_rule(&self, user_id: &str, rule_id: Uuid) -> Result<(), KbError> {
        self.repo.delete_smart_rule(user_id, rule_id).await
    }

    async fn run_smart_rule(
        &self,
        user_id: &str,
        rule_id: Uuid,
    ) -> Result<KbSmartRuleRunResult, KbError> {
        let res = self.execute_smart_rule(user_id, rule_id).await?;
        tracing::info!(
            action = "kb.smart_rule.run",
            rule_id = %rule_id,
            matched = res.matched_count,
            modified = res.modified_record_ids.len(),
            routines_started = res.started_routine_ids.len(),
            routines_failed = res.failed_routine_ids.len(),
            "executed kb smart rule"
        );
        Ok(res)
    }

    #[tracing::instrument(name = "kb.smart_rule.run_due", skip_all, err, fields(claimed = tracing::field::Empty, ran = tracing::field::Empty))]
    async fn run_due_scheduled_smart_rules(&self) -> Result<usize, KbError> {
        let due = self
            .repo
            .claim_due_scheduled_smart_rules(SCHEDULED_SMART_RULE_BATCH)
            .await?;
        let span = tracing::Span::current();
        span.record("claimed", due.len());
        let mut ran = 0;
        for (rule_id, creator) in due {
            match self.execute_smart_rule(&creator, rule_id).await {
                Ok(res) => {
                    ran += 1;
                    tracing::info!(
                        action = "kb.smart_rule.scheduled_run",
                        rule_id = %rule_id,
                        matched = res.matched_count,
                        modified = res.modified_record_ids.len(),
                        routines_started = res.started_routine_ids.len(),
                        routines_failed = res.failed_routine_ids.len(),
                        "ran scheduled kb smart rule"
                    );
                }
                Err(error) => {
                    tracing::warn!(rule_id = %rule_id, error = %error, "scheduled kb smart rule failed");
                }
            }
        }
        span.record("ran", ran);
        Ok(ran)
    }
}

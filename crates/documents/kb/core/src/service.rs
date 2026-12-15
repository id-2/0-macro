//! Domain service implementation for Knowledge Base Phase 1.

#[cfg(test)]
mod test;

use uuid::Uuid;

use super::{
    extractor::{extract_document_mentions, extract_payload},
    models::{
        CreateKbDatabaseCommand, CreateKbGroupCommand, CreateKbRecordCommand,
        CreateKbSmartGroupCommand, DEFAULT_KB_LIMIT, KbBootstrapResponse, KbDatabase, KbError,
        KbGroup, KbRecordDetail, KbRecordSummary, KbSearchQuery, KbSearchResult, KbSmartGroup,
        KbSmartGroupPredicate, KbSmartGroupRunResult, KbTag, MAX_KB_LIMIT, MAX_KB_PAYLOAD_BYTES,
        MAX_KB_TAG_BATCH, UpdateKbRecordCommand, UpdateKbRecordTagsCommand,
        UpdateKbSmartGroupCommand, parse_kb_record_id,
    },
    ports::{KbRepository, KbService},
};

/// Domain service orchestrating Knowledge Base validation, extraction, and repository calls.
#[derive(Clone)]
pub struct KbServiceImpl<R> {
    repo: R,
}

impl<R> KbServiceImpl<R> {
    /// Construct a new domain service backed by `repo`.
    pub fn new(repo: R) -> Self {
        Self { repo }
    }
}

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
    if embedding.len() != 1536 {
        return Err(KbError::BadRequest(format!(
            "{field} must have exactly 1536 dimensions"
        )));
    }
    if !embedding.iter().all(|v| v.is_finite()) {
        return Err(KbError::BadRequest(format!(
            "{field} must contain only finite floats"
        )));
    }
    Ok(())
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

impl<R: KbRepository> KbService for KbServiceImpl<R> {
    async fn bootstrap(&self, user_id: &str) -> Result<KbBootstrapResponse, KbError> {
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
        Ok(group)
    }

    async fn create_record(
        &self,
        user_id: &str,
        cmd: CreateKbRecordCommand,
    ) -> Result<KbRecordSummary, KbError> {
        if let Some(embedding) = &cmd.embedding {
            validate_embedding(embedding, "embedding")?;
        }
        if cmd.tags.len() > MAX_KB_TAG_BATCH {
            return Err(KbError::BadRequest(format!(
                "too many tags (max {MAX_KB_TAG_BATCH})"
            )));
        }

        let extracted = extract_payload(&cmd)?;
        let summary = self.repo.create_record(user_id, &cmd, &extracted).await?;
        tracing::info!(
            action = "kb.record.create",
            record_id = %summary.id,
            database_id = %summary.kb_database_id,
            capture_source = summary.capture_source.as_str(),
            "captured kb record"
        );
        Ok(summary)
    }

    async fn get_record(&self, user_id: &str, id_or_uri: &str) -> Result<KbRecordDetail, KbError> {
        let document_id = parse_kb_record_id(id_or_uri)?;
        self.repo.get_record(user_id, &document_id).await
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
        let mentions = cmd.content.as_deref().map(extract_document_mentions);
        let detail = self
            .repo
            .update_record(user_id, &document_id, &cmd, mentions.as_deref())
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
        let tags = self
            .repo
            .update_record_tags(user_id, &document_id, &cmd)
            .await?;
        tracing::info!(
            action = "kb.record.tag",
            record_id = %document_id,
            "updated kb record tags"
        );
        Ok(tags)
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
}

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
        KbSmartGroupRunResult, KbTag, MAX_KB_LIMIT, UpdateKbRecordCommand,
        UpdateKbRecordTagsCommand, UpdateKbSmartGroupCommand, parse_kb_record_id,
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
            actor_user_id = user_id,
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
            actor_user_id = user_id,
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
        if let Some(embedding) = &cmd.embedding
            && embedding.len() != 1536
        {
            return Err(KbError::BadRequest(
                "embedding must have exactly 1536 dimensions".into(),
            ));
        }

        let extracted = extract_payload(&cmd)?;
        let summary = self.repo.create_record(user_id, &cmd, &extracted).await?;
        tracing::info!(
            actor_user_id = user_id,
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
        let mentions = cmd.content.as_deref().map(extract_document_mentions);
        let detail = self
            .repo
            .update_record(user_id, &document_id, &cmd, mentions.as_deref())
            .await?;
        tracing::info!(
            actor_user_id = user_id,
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
        let tags = self
            .repo
            .update_record_tags(user_id, &document_id, &cmd)
            .await?;
        tracing::info!(
            actor_user_id = user_id,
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
        if let Some(embedding) = &query.query_embedding
            && embedding.len() != 1536
        {
            return Err(KbError::BadRequest(
                "queryEmbedding must have exactly 1536 dimensions".into(),
            ));
        }
        query.limit = Some(clamp_limit(query.limit));
        query.file_types = query
            .file_types
            .into_iter()
            .map(|ft| ft.trim().trim_start_matches('.').to_ascii_lowercase())
            .filter(|ft| !ft.is_empty())
            .collect();
        self.repo.search(user_id, &query).await
    }

    async fn create_smart_group(
        &self,
        user_id: &str,
        mut cmd: CreateKbSmartGroupCommand,
    ) -> Result<KbSmartGroup, KbError> {
        cmd.name = normalize_non_empty(&cmd.name, "smart group name")?;
        cmd.limit = Some(clamp_limit(cmd.limit));
        cmd.predicate.file_types = cmd
            .predicate
            .file_types
            .into_iter()
            .map(|ft| ft.trim().trim_start_matches('.').to_ascii_lowercase())
            .filter(|ft| !ft.is_empty())
            .collect();
        let sg = self.repo.create_smart_group(user_id, &cmd).await?;
        tracing::info!(
            actor_user_id = user_id,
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
            predicate.file_types = predicate
                .file_types
                .drain(..)
                .map(|ft| ft.trim().trim_start_matches('.').to_ascii_lowercase())
                .filter(|ft| !ft.is_empty())
                .collect();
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
            .run_smart_group(user_id, smart_group_id, clamp_limit(limit), cursor)
            .await
    }
}

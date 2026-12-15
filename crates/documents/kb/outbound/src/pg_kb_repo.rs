//! PostgreSQL implementation of [`KbRepository`].

mod access;
mod databases;
mod records;
mod search;
mod smart_groups;
mod tags;
#[cfg(test)]
mod test;

use sqlx::PgPool;
use uuid::Uuid;

use access::check_document_edit_tx;
use search::execute_single_search_query;
use tags::apply_tags_tx;

#[cfg(test)]
pub(crate) use search::explain_search_query;

use kb_core::{
    models::{
        CreateKbDatabaseCommand, CreateKbGroupCommand, CreateKbRecordCommand,
        CreateKbSmartGroupCommand, ExtractedPayload, KbBootstrapResponse, KbDatabase, KbError,
        KbGroup, KbRecordDetail, KbRecordSummary, KbSearchQuery, KbSearchResult, KbSmartGroup,
        KbSmartGroupRunResult, KbTag, UpdateKbRecordCommand, UpdateKbRecordTagsCommand,
        UpdateKbSmartGroupCommand,
    },
    ports::KbRepository,
};

/// PostgreSQL-backed Knowledge Base repository.
#[derive(Clone)]
pub struct PgKbRepo {
    pub(super) pool: PgPool,
}

impl PgKbRepo {
    /// Construct a new PostgreSQL KB repository.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl KbRepository for PgKbRepo {
    async fn bootstrap(&self, user_id: &str) -> Result<KbBootstrapResponse, KbError> {
        self.bootstrap_impl(user_id).await
    }

    async fn create_database(
        &self,
        user_id: &str,
        cmd: &CreateKbDatabaseCommand,
    ) -> Result<KbDatabase, KbError> {
        self.create_database_impl(user_id, cmd).await
    }

    async fn create_group(
        &self,
        user_id: &str,
        cmd: &CreateKbGroupCommand,
    ) -> Result<KbGroup, KbError> {
        self.create_group_impl(user_id, cmd).await
    }

    async fn create_record(
        &self,
        user_id: &str,
        cmd: &CreateKbRecordCommand,
        extracted: &ExtractedPayload,
    ) -> Result<KbRecordSummary, KbError> {
        self.create_record_impl(user_id, cmd, extracted).await
    }

    async fn get_record(
        &self,
        user_id: &str,
        document_id: &str,
    ) -> Result<KbRecordDetail, KbError> {
        self.get_record_impl(user_id, document_id).await
    }

    async fn update_record(
        &self,
        user_id: &str,
        document_id: &str,
        cmd: &UpdateKbRecordCommand,
        mentioned_document_ids: Option<&[String]>,
    ) -> Result<KbRecordDetail, KbError> {
        self.update_record_impl(user_id, document_id, cmd, mentioned_document_ids)
            .await
    }

    async fn update_record_tags(
        &self,
        user_id: &str,
        document_id: &str,
        cmd: &UpdateKbRecordTagsCommand,
    ) -> Result<Vec<KbTag>, KbError> {
        let mut tx = self.pool.begin().await.map_err(anyhow::Error::from)?;
        if !check_document_edit_tx(&mut tx, user_id, document_id).await? {
            return Err(KbError::NotFound);
        }
        let tags = apply_tags_tx(&mut tx, user_id, document_id, cmd).await?;
        tx.commit().await.map_err(anyhow::Error::from)?;
        Ok(tags)
    }

    async fn search(
        &self,
        user_id: &str,
        query: &KbSearchQuery,
    ) -> Result<KbSearchResult, KbError> {
        execute_single_search_query(&self.pool, user_id, query).await
    }

    async fn create_smart_group(
        &self,
        user_id: &str,
        cmd: &CreateKbSmartGroupCommand,
    ) -> Result<KbSmartGroup, KbError> {
        self.create_smart_group_impl(user_id, cmd).await
    }

    async fn update_smart_group(
        &self,
        user_id: &str,
        smart_group_id: Uuid,
        cmd: &UpdateKbSmartGroupCommand,
    ) -> Result<KbSmartGroup, KbError> {
        self.update_smart_group_impl(user_id, smart_group_id, cmd)
            .await
    }

    async fn delete_smart_group(&self, user_id: &str, smart_group_id: Uuid) -> Result<(), KbError> {
        self.delete_smart_group_impl(user_id, smart_group_id).await
    }

    async fn run_smart_group(
        &self,
        user_id: &str,
        smart_group_id: Uuid,
        limit: Option<i64>,
        cursor: Option<&str>,
    ) -> Result<KbSmartGroupRunResult, KbError> {
        self.run_smart_group_impl(user_id, smart_group_id, limit, cursor)
            .await
    }
}

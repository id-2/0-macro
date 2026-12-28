//! PostgreSQL implementation of [`KbRepository`].

mod access;
mod agent_levels;
mod classify;
mod databases;
mod records;
mod replicants;
mod search;
mod smart_groups;
mod smart_rules;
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
    classify::ClassifyInput,
    models::{
        CreateKbDatabaseCommand, CreateKbGroupCommand, CreateKbRecordCommand,
        CreateKbSmartGroupCommand, CreateKbSmartRuleCommand, ExtractedPayload, KbBootstrapResponse,
        KbDatabase, KbError, KbGroup, KbRecordBlobMeta, KbRecordDetail, KbRecordSummary,
        KbSearchQuery, KbSearchResult, KbSmartGroup, KbSmartGroupRunResult, KbSmartRule,
        KbSmartRuleRunResult, KbSmartRuleTrigger, KbTag, KbTagCount, UpdateKbRecordCommand,
        UpdateKbRecordTagsCommand, UpdateKbSmartGroupCommand, UpdateKbSmartRuleCommand,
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

    async fn ensure_default_inbox(&self, user_id: &str) -> Result<Option<KbDatabase>, KbError> {
        self.ensure_default_inbox_impl(user_id).await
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
        self.refuse_withheld(user_id, document_id).await?;
        let mut record = self.get_record_impl(user_id, document_id).await?;
        self.drop_withheld_links(user_id, &mut record).await?;
        Ok(record)
    }

    async fn get_record_blob_meta(
        &self,
        user_id: &str,
        document_id: &str,
    ) -> Result<KbRecordBlobMeta, KbError> {
        self.refuse_withheld(user_id, document_id).await?;
        self.get_record_blob_meta_impl(user_id, document_id).await
    }

    async fn update_record(
        &self,
        user_id: &str,
        document_id: &str,
        cmd: &UpdateKbRecordCommand,
        mentioned_document_ids: Option<&[String]>,
        embedding: Option<&[f32]>,
        content_location: Option<&str>,
    ) -> Result<KbRecordDetail, KbError> {
        self.refuse_withheld(user_id, document_id).await?;
        let mut record = self
            .update_record_impl(
                user_id,
                document_id,
                cmd,
                mentioned_document_ids,
                embedding,
                content_location,
            )
            .await?;
        self.drop_withheld_links(user_id, &mut record).await?;
        Ok(record)
    }

    async fn update_record_tags(
        &self,
        user_id: &str,
        document_id: &str,
        cmd: &UpdateKbRecordTagsCommand,
    ) -> Result<Vec<KbTag>, KbError> {
        self.refuse_withheld(user_id, document_id).await?;
        let mut tx = self.pool.begin().await.map_err(anyhow::Error::from)?;
        if !check_document_edit_tx(&mut tx, user_id, document_id).await? {
            return Err(KbError::NotFound);
        }
        let tags = apply_tags_tx(&mut tx, user_id, document_id, cmd).await?;
        tx.commit().await.map_err(anyhow::Error::from)?;
        Ok(tags)
    }

    async fn add_replicant(
        &self,
        user_id: &str,
        document_id: &str,
        group_id: &str,
    ) -> Result<KbRecordDetail, KbError> {
        self.refuse_withheld(user_id, document_id).await?;
        let mut record = self
            .add_replicant_impl(user_id, document_id, group_id)
            .await?;
        self.drop_withheld_links(user_id, &mut record).await?;
        Ok(record)
    }

    async fn remove_replicant(
        &self,
        user_id: &str,
        document_id: &str,
        group_id: &str,
    ) -> Result<KbRecordDetail, KbError> {
        self.refuse_withheld(user_id, document_id).await?;
        let mut record = self
            .remove_replicant_impl(user_id, document_id, group_id)
            .await?;
        self.drop_withheld_links(user_id, &mut record).await?;
        Ok(record)
    }

    async fn load_classify_input(
        &self,
        user_id: &str,
        document_id: &str,
    ) -> Result<ClassifyInput, KbError> {
        self.refuse_withheld(user_id, document_id).await?;
        self.load_classify_input_impl(user_id, document_id).await
    }

    async fn list_tags(
        &self,
        user_id: &str,
        database_id: Option<Uuid>,
    ) -> Result<Vec<KbTagCount>, KbError> {
        self.list_tags_impl(user_id, database_id).await
    }

    async fn search(
        &self,
        user_id: &str,
        query: &KbSearchQuery,
    ) -> Result<KbSearchResult, KbError> {
        let mut found = execute_single_search_query(&self.pool, user_id, query).await?;
        self.drop_withheld_records(user_id, &mut found.items)
            .await?;
        Ok(found)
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
        let mut run = self
            .run_smart_group_impl(user_id, smart_group_id, limit, cursor)
            .await?;
        self.drop_withheld_records(user_id, &mut run.items).await?;
        Ok(run)
    }

    async fn list_smart_rules(
        &self,
        user_id: &str,
        database_id: Uuid,
    ) -> Result<Vec<KbSmartRule>, KbError> {
        self.list_smart_rules_impl(user_id, database_id).await
    }

    async fn create_smart_rule(
        &self,
        user_id: &str,
        cmd: &CreateKbSmartRuleCommand,
    ) -> Result<KbSmartRule, KbError> {
        self.create_smart_rule_impl(user_id, cmd).await
    }

    async fn update_smart_rule(
        &self,
        user_id: &str,
        rule_id: Uuid,
        cmd: &UpdateKbSmartRuleCommand,
    ) -> Result<KbSmartRule, KbError> {
        self.update_smart_rule_impl(user_id, rule_id, cmd).await
    }

    async fn delete_smart_rule(&self, user_id: &str, rule_id: Uuid) -> Result<(), KbError> {
        self.delete_smart_rule_impl(user_id, rule_id).await
    }

    async fn run_smart_rule(
        &self,
        user_id: &str,
        rule_id: Uuid,
    ) -> Result<KbSmartRuleRunResult, KbError> {
        self.run_smart_rule_impl(user_id, rule_id).await
    }

    async fn can_edit_database(&self, user_id: &str, database_id: Uuid) -> Result<bool, KbError> {
        self.can_edit_database_impl(user_id, database_id).await
    }

    async fn claim_due_scheduled_smart_rules(
        &self,
        limit: i64,
    ) -> Result<Vec<(Uuid, String)>, KbError> {
        self.claim_due_scheduled_smart_rules_impl(limit).await
    }

    async fn evaluate_triggered_smart_rules(
        &self,
        user_id: &str,
        document_id: &str,
        trigger: KbSmartRuleTrigger,
    ) -> Result<kb_core::models::KbTriggeredSmartRules, KbError> {
        self.evaluate_triggered_smart_rules_impl(user_id, document_id, trigger)
            .await
    }
}

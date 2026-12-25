//! What people keep from an agent, applied to records after they are read:
//! KB queries have their own access rules, so they do not pass the shared
//! document checks that apply it.

use std::collections::HashSet;

use entity_access_outbound::documents_withheld_from_agent;
use kb_core::models::{KbError, KbRecordDetail, KbRecordSummary};
use rox_user_id::user_id::RoxUserIdStr;
use uuid::Uuid;

use super::PgKbRepo;

/// The stored form of a document id, however the caller spelled it.
fn stored_id(id: &str) -> String {
    Uuid::parse_str(id).map_or_else(|_| id.to_owned(), |id| id.to_string())
}

impl PgKbRepo {
    /// Whether each of `ids` is withheld from `user_id`; a person has none.
    async fn withheld(
        &self,
        user_id: &str,
        ids: impl Iterator<Item = &str>,
    ) -> Result<HashSet<String>, KbError> {
        // Every agent account has a well-formed user id, so an id that is not
        // one names no agent.
        let Some(user) = RoxUserIdStr::parse_from_str(user_id)
            .ok()
            .filter(|user| user.is_agent_account())
        else {
            return Ok(HashSet::new());
        };
        let ids: Vec<String> = ids.map(stored_id).collect();
        let withheld = documents_withheld_from_agent(&self.pool, &user, &ids)
            .await
            .map_err(anyhow::Error::from)?;
        Ok(withheld.into_keys().collect())
    }

    /// Answers as for a missing record when its owner keeps it from `user_id`.
    pub(super) async fn refuse_withheld(
        &self,
        user_id: &str,
        document_id: &str,
    ) -> Result<(), KbError> {
        let withheld = self.withheld(user_id, std::iter::once(document_id)).await?;
        if withheld.is_empty() {
            Ok(())
        } else {
            Err(KbError::NotFound)
        }
    }

    /// Leaves out the records kept from `user_id`. Being found says something
    /// about a record, so none is shown as a placeholder.
    pub(super) async fn drop_withheld_records(
        &self,
        user_id: &str,
        records: &mut Vec<KbRecordSummary>,
    ) -> Result<(), KbError> {
        let withheld = self
            .withheld(user_id, records.iter().map(|record| record.id.as_str()))
            .await?;
        records.retain(|record| !withheld.contains(&record.id));
        Ok(())
    }

    /// Leaves out of `record` the names of documents kept from `user_id` that
    /// it links to, is linked from, or resembles.
    pub(super) async fn drop_withheld_links(
        &self,
        user_id: &str,
        record: &mut KbRecordDetail,
    ) -> Result<(), KbError> {
        let links = record.inbound_links.iter().chain(&record.outbound_links);
        let related = record.see_also.iter().map(|item| item.id.as_str());
        let withheld = self
            .withheld(
                user_id,
                links.map(|link| link.entity_id.as_str()).chain(related),
            )
            .await?;
        if withheld.is_empty() {
            return Ok(());
        }
        let open = |id: &str| !withheld.contains(&stored_id(id));
        record.inbound_links.retain(|link| open(&link.entity_id));
        record.outbound_links.retain(|link| open(&link.entity_id));
        record.see_also.retain(|item| open(&item.id));
        Ok(())
    }
}

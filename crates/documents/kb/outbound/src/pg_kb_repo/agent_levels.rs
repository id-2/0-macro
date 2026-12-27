//! What people keep from an agent, applied to records after they are read:
//! KB queries have their own access rules, so they do not pass the shared
//! document checks that apply it.

use std::collections::HashSet;

use entity_access_outbound::{documents_withheld_from_agent, refuse_document_to_agent};
use kb_core::models::{KbError, KbRecordDetail, KbRecordSummary};
use rox_user_id::{lowercased::Lowercase, user_id::RoxUserId};
use uuid::Uuid;

use super::PgKbRepo;

/// The stored form of a document id, however the caller spelled it.
fn stored_id(id: &str) -> String {
    Uuid::parse_str(id).map_or_else(|_| id.to_owned(), |id| id.to_string())
}

/// `user_id` when it names an agent. Every agent account has a well-formed
/// user id, so an id that is not one names no agent.
fn agent(user_id: &str) -> Option<RoxUserId<Lowercase<'_>>> {
    let user = RoxUserId::parse_from_str(user_id).ok()?.lowercase();
    user.is_agent_account().then_some(user)
}

impl PgKbRepo {
    /// Whether each of `ids` is withheld from `user_id`; a person has none.
    async fn withheld(
        &self,
        user_id: &str,
        ids: impl Iterator<Item = &str>,
    ) -> Result<HashSet<String>, KbError> {
        let Some(user) = agent(user_id) else {
            return Ok(HashSet::new());
        };
        let ids: Vec<String> = ids.map(stored_id).collect();
        let withheld = documents_withheld_from_agent(&self.pool, &user, &ids)
            .await
            .map_err(anyhow::Error::from)?;
        Ok(withheld.into_keys().collect())
    }

    /// Answers as for a missing record when its owner keeps it from
    /// `user_id`, and logs that for the owner.
    pub(super) async fn refuse_withheld(
        &self,
        user_id: &str,
        document_id: &str,
    ) -> Result<(), KbError> {
        let Some(user) = agent(user_id) else {
            return Ok(());
        };
        let withheld = refuse_document_to_agent(&self.pool, &user, &stored_id(document_id))
            .await
            .map_err(anyhow::Error::from)?;
        withheld.map_or(Ok(()), |_| Err(KbError::NotFound))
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

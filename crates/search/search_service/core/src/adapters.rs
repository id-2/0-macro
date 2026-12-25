//! The adapters the search routes read through, as one type the host picks.

use std::{
    collections::{HashMap, HashSet},
    future::Future,
};

use crm_core::search_service::CrmSearchService;
use properties_types::EntityReference;
use properties_types::service::entity_property_with_definition::EntityPropertyWithDefinition;
use rox_authorization_core::ports::RoxAuthorizationService;
use rox_user_id::{
    lowercased::Lowercase,
    user_id::{RoxUserId, RoxUserIdStr},
};
use uuid::Uuid;

use crate::agent_session::AgentSessionSearchSource;
use crate::content::ContentIndex;
use crate::email_search::EmailSearchSource;
use crate::operator_names::OperatorNameSource;

/// Adapter doubles for search tests that use internal authentication and skip CRM.
#[cfg(feature = "test-utils")]
pub mod test_support;

/// The host's authentication and data access choices for the search routes.
/// The host builds the adapters and puts them in the route state.
pub trait SearchAdapters: Clone + Send + Sync + 'static {
    /// Authenticates search requests using the host's authorization service.
    type Authorization: RoxAuthorizationService;
    /// Searches and enriches CRM companies with the caller's CRM capability.
    type Crm: CrmSearchService;
    /// Resolves the caller's team membership to mint CRM capability receipts.
    type TeamAccess: entity_access_core::ports::EntityAccessService;
    /// Reads the email threads a search's filters reach.
    type Emails: EmailSearchSource + Send + Sync;
    /// Reads what the names typed into search operators name.
    type OperatorNames: OperatorNameSource;
    /// Reads the agent sessions the caller may search.
    type AgentSessions: AgentSessionSearchSource + Send + Sync;
    /// Why a content index query failed.
    type IndexError: Send;
    /// The content index.
    type Content<'a>: ContentIndex<Error = Self::IndexError>
    where
        Self: 'a;

    /// The CRM service used for name search and enrichment.
    fn crm_search(&self) -> &Self::Crm;

    /// Read enrichment properties keyed by entity ID, including tags visible to the viewer.
    fn entity_properties(
        &self,
        entity_refs: &[EntityReference],
        property_ids: &[Uuid],
        viewer: &RoxUserIdStr<'_>,
    ) -> impl Future<Output = anyhow::Result<HashMap<String, Vec<EntityPropertyWithDefinition>>>> + Send;

    /// The ids among `documents` and `email_threads` whose content their owners
    /// keep from the agent `viewer` names; none for a person.
    fn withheld_from_agent(
        &self,
        viewer: &RoxUserId<Lowercase<'_>>,
        documents: &[Uuid],
        email_threads: &[Uuid],
    ) -> impl Future<Output = anyhow::Result<HashSet<Uuid>>> + Send;

    /// The email thread reads for one request.
    fn emails(&self) -> Self::Emails;

    /// The operator name reads for one request.
    fn operator_names(&self) -> Self::OperatorNames;

    /// The agent session reads for one request.
    fn agent_sessions(&self) -> Self::AgentSessions;

    /// The content index for one request.
    fn content(&self) -> Self::Content<'_>;
}

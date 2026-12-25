//! What people keep from an agent, applied to the rows of a page after they
//! are read: a withheld document or email thread is left out, or shown as a
//! placeholder when the agent may know it exists.

use agent_object_access_core::models::AccessLevel as AgentLevel;
use email_core::models::PreviewViewStandardLabel;
use non_empty::IsEmpty;

use super::*;

/// What stands in for the title of an object the agent may not read.
const PLACEHOLDER_TITLE: &str = "Restricted";

/// Which kinds a page may show placeholders of.
///
/// A row that passed a filter or sits in a value's order tells the agent
/// about its content, so a kind has placeholders only in a list by time that
/// nothing narrowed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Placeholders {
    documents: bool,
    email_threads: bool,
}

impl Placeholders {
    /// Withheld objects are always left out.
    pub(super) const NONE: Self = Self {
        documents: false,
        email_threads: false,
    };

    /// The kinds `req` lists without narrowing them.
    pub(super) fn for_request(req: &SoupRequest<Option<EntityFilterAst>>) -> Self {
        if !matches!(req.cursor, SoupQuery::Simple(_)) {
            return Self::NONE;
        }
        let whole_mailbox = matches!(
            req.email_preview_view,
            PreviewView::StandardLabel(
                PreviewViewStandardLabel::Inbox | PreviewViewStandardLabel::All
            )
        );
        match req.entity_ast() {
            None => Self {
                documents: true,
                email_threads: whole_mailbox,
            },
            Some(ast)
                if ast.favorites_only == Some(true)
                    || ast.crm_association.is_some()
                    || ast.properties_filter.is_some() =>
            {
                Self::NONE
            }
            Some(ast) => Self {
                documents: ast.document_filter.is_none(),
                email_threads: whole_mailbox && ast.email_filter.is_empty(),
            },
        }
    }
}

/// The ids of the page's documents and email threads.
fn restricted_kinds<'a>(items: impl Iterator<Item = &'a SoupItem<()>>) -> (Vec<Uuid>, Vec<Uuid>) {
    let (mut documents, mut threads) = (Vec::new(), Vec::new());
    for item in items {
        match item {
            SoupItem::Document(document) => documents.push(document.id),
            SoupItem::EmailThread(thread) => threads.push(thread.thread.id),
            _ => {}
        }
    }
    (documents, threads)
}

/// `item` with nothing left but what `level` shows: its id, type and owner,
/// and from `read_metadata` up when it was last updated. Times below that are
/// the epoch.
fn placeholder(item: SoupItem<()>, level: AgentLevel) -> SoupItem<()> {
    let time = |updated_at| {
        if level >= AgentLevel::ReadMetadata {
            updated_at
        } else {
            chrono::DateTime::UNIX_EPOCH
        }
    };
    match item {
        SoupItem::Document(document) => {
            let updated_at = time(document.updated_at);
            SoupItem::Document(soup_types::document::SoupDocument {
                appearance: None,
                id: document.id,
                document_version_id: 0,
                owner_id: document.owner_id,
                name: PLACEHOLDER_TITLE.to_owned(),
                file_type: None,
                sha: None,
                project_id: None,
                branched_from_id: None,
                branched_from_version_id: None,
                document_family_id: None,
                created_at: updated_at,
                updated_at,
                viewed_at: None,
                sub_type: None,
                deleted_at: None,
                extra: (),
            })
        }
        SoupItem::EmailThread(thread) => {
            let updated_at = time(thread.thread.updated_at);
            SoupItem::EmailThread(soup_types::email_thread::SoupEnrichedEmailThreadPreview {
                thread: soup_types::email_thread::SoupEmailThreadPreview {
                    id: thread.thread.id,
                    provider_id: None,
                    owner_id: thread.thread.owner_id,
                    inbox_visible: true,
                    is_read: true,
                    is_draft: false,
                    is_important: false,
                    is_signal: false,
                    name: Some(PLACEHOLDER_TITLE.to_owned()),
                    snippet: None,
                    sender_email: None,
                    sender_name: None,
                    sender_photo_url: None,
                    sort_ts: updated_at,
                    created_at: updated_at,
                    updated_at,
                    viewed_at: None,
                    project_id: None,
                },
                attachments: Vec::new(),
                participants: Vec::new(),
                labels: Vec::new(),
                extra: (),
            })
        }
        other => other,
    }
}

/// The level of each withheld document and email thread among `items`; empty
/// for anyone who is not an agent. A failed read fails the page.
pub(super) async fn withheld<'a, T>(
    storage: &T,
    user: &RoxUserIdStr<'_>,
    items: impl Iterator<Item = &'a SoupItem<()>>,
) -> Result<HashMap<Uuid, AgentLevel>, SoupErr>
where
    T: SoupRepo,
    anyhow::Error: From<T::Err>,
{
    if !user.is_agent_account() {
        return Ok(HashMap::new());
    }
    let (documents, threads) = restricted_kinds(items);
    withheld_ids(storage, user, &documents, &threads).await
}

/// `entities` without the withheld documents and email threads.
pub(super) async fn without_withheld<T>(
    storage: &T,
    user: &RoxUserIdStr<'_>,
    mut entities: Vec<Entity<'static>>,
) -> Result<Vec<Entity<'static>>, SoupErr>
where
    T: SoupRepo,
    anyhow::Error: From<T::Err>,
{
    if !user.is_agent_account() {
        return Ok(entities);
    }
    let ids = |kind: EntityType| -> Vec<Uuid> {
        entities
            .iter()
            .filter(|entity| entity.entity_type == kind)
            .filter_map(|entity| Uuid::parse_str(&entity.entity_id).ok())
            .collect()
    };
    let withheld = withheld_ids(
        storage,
        user,
        &ids(EntityType::Document),
        &ids(EntityType::EmailThread),
    )
    .await?;
    entities.retain(|entity| {
        !matches!(
            entity.entity_type,
            EntityType::Document | EntityType::EmailThread
        ) || Uuid::parse_str(&entity.entity_id).is_ok_and(|id| !withheld.contains_key(&id))
    });
    Ok(entities)
}

async fn withheld_ids<T>(
    storage: &T,
    user: &RoxUserIdStr<'_>,
    documents: &[Uuid],
    threads: &[Uuid],
) -> Result<HashMap<Uuid, AgentLevel>, SoupErr>
where
    T: SoupRepo,
    anyhow::Error: From<T::Err>,
{
    if documents.is_empty() && threads.is_empty() {
        return Ok(HashMap::new());
    }
    Ok(storage
        .withheld_from_agent(user.copied(), documents, threads)
        .await
        .map_err(anyhow::Error::from)?)
}

/// The candidate as an agent holding `withheld` on it sees it.
pub(super) fn restrict(
    mut candidate: SoupCandidate,
    withheld: &HashMap<Uuid, AgentLevel>,
    placeholders: Placeholders,
) -> Option<SoupCandidate> {
    let (id, shown) = match &candidate.item {
        SoupItem::Document(document) => (document.id, placeholders.documents),
        SoupItem::EmailThread(thread) => (thread.thread.id, placeholders.email_threads),
        _ => return Some(candidate),
    };
    let Some(level) = withheld.get(&id) else {
        return Some(candidate);
    };
    if !shown || *level < AgentLevel::Discover {
        return None;
    }
    candidate.item = placeholder(candidate.item, *level);
    candidate.document_server_facts = None;
    candidate.sort_key = None;
    candidate.is_placeholder = true;
    Some(candidate)
}

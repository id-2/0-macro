//! Side-conversation link projection stored in extension storage.
//!
//! Stores links under `links/<source_id>/<child_id>` and reverse lookup under
//! `child/<child_id>`, deduplicating by `(source_id, child_id)`.

use crate::side_chat::host::Host;
use crate::side_chat::{CHILD_PREFIX, LINKS_PREFIX, PackageError};
use serde::{Deserialize, Serialize};

/// Link connecting a side conversation `child_id` back to `(source_id, branch_message_id)`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SideLink {
    pub source_id: String,
    pub child_id: String,
    pub branch_message_id: String,
    pub title: String,
    pub created_at: String,
    #[serde(default)]
    pub closed: bool,
}

fn source_link_key(source_id: &str, child_id: &str) -> String {
    format!("{LINKS_PREFIX}{source_id}/{child_id}")
}

fn child_link_key(child_id: &str) -> String {
    format!("{CHILD_PREFIX}{child_id}")
}

/// Persists both forward (`source -> child`) and reverse (`child -> source`) link entries.
pub async fn record_side_link<H: Host>(host: &H, link: &SideLink) -> Result<(), PackageError> {
    let val = serde_json::to_value(link)
        .map_err(|e| PackageError::new("host_unavailable", format!("serialize link: {e}")))?;
    host.storage_set(
        &source_link_key(&link.source_id, &link.child_id),
        val.clone(),
    )
    .await?;
    host.storage_set(&child_link_key(&link.child_id), val)
        .await?;
    Ok(())
}

/// Lists all side conversations branched from `source_id`, sorted by creation time.
pub async fn list_side_links<H: Host>(
    host: &H,
    source_id: &str,
) -> Result<Vec<SideLink>, PackageError> {
    let prefix = format!("{LINKS_PREFIX}{source_id}/");
    let cap = host.config().max_links_per_source.clamp(1, 100);
    let keys = host.storage_list(&prefix, cap).await?;
    let mut links = Vec::new();
    for key in keys {
        if let Some(stored) = host.storage_get(&key).await?
            && let Ok(link) = serde_json::from_value::<SideLink>(stored.value)
            && link.source_id == source_id
        {
            links.push(link);
        }
    }
    links.sort_by(|a, b| {
        a.created_at
            .cmp(&b.created_at)
            .then(a.child_id.cmp(&b.child_id))
    });
    Ok(links)
}

/// Looks up the source backlink for a side conversation `child_id`.
pub async fn child_backlink<H: Host>(
    host: &H,
    child_id: &str,
) -> Result<Option<SideLink>, PackageError> {
    let Some(stored) = host.storage_get(&child_link_key(child_id)).await? else {
        return Ok(None);
    };
    let link = serde_json::from_value::<SideLink>(stored.value)
        .map_err(|e| PackageError::new("host_unavailable", format!("corrupt link: {e}")))?;
    Ok(Some(link))
}

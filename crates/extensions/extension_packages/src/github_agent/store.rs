//! Extension storage layer for `rox.github-agent` with immediate repo revocation purge.

use super::PackageError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    Issue,
    Pr,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CachedItem {
    pub repo: String,
    pub kind: ItemKind,
    pub number: u64,
    pub title: String,
    pub state: String,
    pub labels: Vec<String>,
    pub html_url: String,
    pub updated_at: String,
    pub synced_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemLink {
    pub repo: String,
    pub kind: ItemKind,
    pub number: u64,
    pub agent_session_id: String,
}

pub trait StoragePort {
    fn storage_get(&self, key: &str) -> Result<Option<Value>, PackageError>;
    fn storage_set(&self, key: &str, value: Value) -> Result<(), PackageError>;
    fn storage_delete(&self, key: &str) -> Result<(), PackageError>;
    fn storage_list(&self, prefix: &str) -> Result<Vec<String>, PackageError>;
}

#[derive(Default)]
pub struct MemoryStore {
    inner: Mutex<BTreeMap<String, Value>>,
}

impl MemoryStore {
    pub fn len(&self) -> usize {
        self.inner.lock().unwrap().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl StoragePort for MemoryStore {
    fn storage_get(&self, key: &str) -> Result<Option<Value>, PackageError> {
        Ok(self.inner.lock().unwrap().get(key).cloned())
    }

    fn storage_set(&self, key: &str, value: Value) -> Result<(), PackageError> {
        self.inner.lock().unwrap().insert(key.to_owned(), value);
        Ok(())
    }

    fn storage_delete(&self, key: &str) -> Result<(), PackageError> {
        self.inner.lock().unwrap().remove(key);
        Ok(())
    }

    fn storage_list(&self, prefix: &str) -> Result<Vec<String>, PackageError> {
        Ok(self
            .inner
            .lock()
            .unwrap()
            .keys()
            .filter(|k| k.starts_with(prefix))
            .cloned()
            .collect())
    }
}

pub fn replace_repo_items<S: StoragePort>(
    store: &S,
    repo: &str,
    items: &[CachedItem],
) -> Result<(), PackageError> {
    let key = format!("items/{repo}");
    let val = serde_json::to_value(items)
        .map_err(|e| PackageError::new("invalid_input", format!("serialize items: {e}")))?;
    store.storage_set(&key, val)
}

pub fn put_link<S: StoragePort>(store: &S, link: &ItemLink) -> Result<(), PackageError> {
    let kind_str = match link.kind {
        ItemKind::Issue => "issue",
        ItemKind::Pr => "pr",
    };
    let key = format!("links/{}/{}/{}", link.repo, kind_str, link.number);
    let val = serde_json::to_value(link)
        .map_err(|e| PackageError::new("invalid_input", format!("serialize link: {e}")))?;
    store.storage_set(&key, val)
}

pub fn list_cached_items<S: StoragePort>(
    store: &S,
    allowed: &BTreeSet<String>,
    filter_repo: Option<&str>,
) -> Result<Vec<CachedItem>, PackageError> {
    let mut out = Vec::new();
    for key in store.storage_list("items/")? {
        let Some(repo) = key.strip_prefix("items/") else {
            continue;
        };
        if !allowed.contains(repo) {
            continue;
        }
        if let Some(target) = filter_repo
            && repo != target
        {
            continue;
        }
        if let Some(val) = store.storage_get(&key)? {
            let mut batch: Vec<CachedItem> = serde_json::from_value(val).unwrap_or_default();
            out.append(&mut batch);
        }
    }
    Ok(out)
}

/// Immediately deletes all cached items, links and sync cursors for `repo`.
pub fn purge_repo<S: StoragePort>(store: &S, repo: &str) -> Result<usize, PackageError> {
    let mut removed = 0usize;
    let item_key = format!("items/{repo}");
    if store.storage_get(&item_key)?.is_some() {
        store.storage_delete(&item_key)?;
        removed += 1;
    }
    let sync_key = format!("sync/{repo}");
    if store.storage_get(&sync_key)?.is_some() {
        store.storage_delete(&sync_key)?;
        removed += 1;
    }
    for link_key in store.storage_list(&format!("links/{repo}/"))? {
        store.storage_delete(&link_key)?;
        removed += 1;
    }
    Ok(removed)
}

pub fn purge_disallowed_repos<S: StoragePort>(
    store: &S,
    allowed: &BTreeSet<String>,
) -> Result<Vec<String>, PackageError> {
    let mut to_purge = BTreeSet::new();
    for key in store.storage_list("items/")? {
        if let Some(repo) = key.strip_prefix("items/")
            && !allowed.contains(repo)
        {
            to_purge.insert(repo.to_owned());
        }
    }
    for key in store.storage_list("links/")? {
        if let Some(rest) = key.strip_prefix("links/") {
            let mut parts = rest.split('/');
            if let (Some(o), Some(r)) = (parts.next(), parts.next()) {
                let repo = format!("{o}/{r}");
                if !allowed.contains(&repo) {
                    to_purge.insert(repo);
                }
            }
        }
    }
    let mut purged = Vec::new();
    for repo in to_purge {
        purge_repo(store, &repo)?;
        purged.push(repo);
    }
    Ok(purged)
}

pub fn delete_all<S: StoragePort>(store: &S) -> Result<usize, PackageError> {
    let keys = store.storage_list("")?;
    let count = keys.len();
    for key in keys {
        store.storage_delete(&key)?;
    }
    Ok(count)
}

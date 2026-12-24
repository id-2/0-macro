use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const PACKAGE_ID: &str = "rox.shared-notes";
pub const VERSION: &str = "0.1.1";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteBlock {
    pub id: String,
    pub text: String,
    pub revision: u64,
    pub last_proposal_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedNote {
    pub document_id: String,
    pub title: String,
    pub revision: u64,
    pub blocks: Vec<NoteBlock>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProposalStatus {
    Pending,
    Accepted,
    Rejected,
    Undone,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteProposal {
    pub id: String,
    pub document_id: String,
    pub block_id: String,
    pub author_id: String,
    pub version: u64,
    pub base_revision: u64,
    pub base_block_text: String,
    pub proposed_text: String,
    pub summary: String,
    pub status: ProposalStatus,
    pub resolved_by: Option<String>,
    pub applied_block_revision: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessRole {
    Editor,
    Viewer,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageError {
    pub code: &'static str,
    pub detail: String,
}

impl PackageError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

pub trait NoteStore {
    fn get_json(&self, key: &str) -> Option<Value>;
    fn set_json(&mut self, key: &str, value: Value);
    fn delete_key(&mut self, key: &str);
    fn list_prefix(&self, prefix: &str) -> Vec<String>;
    fn get_revision(&self, _key: &str) -> Option<u64> {
        None
    }
    fn set_json_if_revision(
        &mut self,
        key: &str,
        value: Value,
        expected_revision: Option<u64>,
    ) -> Result<u64, PackageError> {
        let next = expected_revision.unwrap_or(0) + 1;
        self.set_json(key, value);
        Ok(next)
    }
    fn max_proposal_bytes(&self) -> usize {
        262_144
    }
}

#[derive(Default)]
pub struct MemoryNoteStore {
    pub entries: BTreeMap<String, Value>,
    pub revisions: BTreeMap<String, u64>,
    pub max_bytes: Option<usize>,
}

impl NoteStore for MemoryNoteStore {
    fn get_json(&self, key: &str) -> Option<Value> {
        self.entries.get(key).cloned()
    }

    fn set_json(&mut self, key: &str, value: Value) {
        let next_rev = self.revisions.get(key).copied().unwrap_or(0) + 1;
        self.entries.insert(key.to_owned(), value);
        self.revisions.insert(key.to_owned(), next_rev);
    }

    fn delete_key(&mut self, key: &str) {
        self.entries.remove(key);
        self.revisions.remove(key);
    }

    fn list_prefix(&self, prefix: &str) -> Vec<String> {
        self.entries
            .keys()
            .filter(|k| k.starts_with(prefix))
            .cloned()
            .collect()
    }

    fn get_revision(&self, key: &str) -> Option<u64> {
        self.revisions.get(key).copied()
    }

    fn set_json_if_revision(
        &mut self,
        key: &str,
        value: Value,
        expected_revision: Option<u64>,
    ) -> Result<u64, PackageError> {
        let current = self.revisions.get(key).copied().unwrap_or(0);
        if let Some(expected) = expected_revision
            && current != expected
        {
            return Err(PackageError::new(
                "version_conflict",
                format!(
                    "storage revision conflict on {key}: expected {expected}, actual {current}"
                ),
            ));
        }
        let next_rev = current + 1;
        self.entries.insert(key.to_owned(), value);
        self.revisions.insert(key.to_owned(), next_rev);
        Ok(next_rev)
    }

    fn max_proposal_bytes(&self) -> usize {
        self.max_bytes.unwrap_or(262_144)
    }
}

pub struct ProposeInput<'a> {
    pub document_id: &'a str,
    pub proposal_id: &'a str,
    pub block_id: &'a str,
    pub author_id: &'a str,
    pub base_revision: u64,
    pub proposed_text: &'a str,
    pub summary: &'a str,
}

pub struct SharedNotes;

impl SharedNotes {
    pub const HANDLERS: &'static [&'static str] = &[
        "toolNotesRead",
        "toolNotesPropose",
        "toolNotesResolve",
        "migrateToV1",
    ];

    pub fn note_key(document_id: &str) -> String {
        format!("note/{document_id}")
    }

    pub fn proposal_key(document_id: &str, proposal_id: &str) -> String {
        format!("proposal/{document_id}/{proposal_id}")
    }

    pub fn save_note<S: NoteStore>(store: &mut S, note: &SharedNote) -> Result<(), PackageError> {
        let val = serde_json::to_value(note)
            .map_err(|e| PackageError::new("invalid_input", e.to_string()))?;
        store.set_json(&Self::note_key(&note.document_id), val);
        Ok(())
    }

    pub fn read_note<S: NoteStore>(store: &S, document_id: &str) -> Result<Value, PackageError> {
        let note: SharedNote = store
            .get_json(&Self::note_key(document_id))
            .ok_or_else(|| PackageError::new("document_not_found", "note not found"))
            .and_then(|v| {
                serde_json::from_value(v)
                    .map_err(|e| PackageError::new("invalid_input", e.to_string()))
            })?;
        let prefix = format!("proposal/{document_id}/");
        let mut proposals = Vec::new();
        for key in store.list_prefix(&prefix) {
            if let Some(v) = store.get_json(&key)
                && let Ok(p) = serde_json::from_value::<NoteProposal>(v)
            {
                proposals.push(p);
            }
        }
        Ok(json!({ "note": note, "proposals": proposals }))
    }

    pub fn propose<S: NoteStore>(
        store: &mut S,
        input: &ProposeInput<'_>,
    ) -> Result<NoteProposal, PackageError> {
        if input.proposed_text.len() > store.max_proposal_bytes() {
            return Err(PackageError::new(
                "proposal_too_large",
                "proposal exceeds configured byte limit",
            ));
        }
        let note: SharedNote = store
            .get_json(&Self::note_key(input.document_id))
            .ok_or_else(|| PackageError::new("document_not_found", "note not found"))
            .and_then(|v| {
                serde_json::from_value(v)
                    .map_err(|e| PackageError::new("invalid_input", e.to_string()))
            })?;
        let block = note
            .blocks
            .iter()
            .find(|b| b.id == input.block_id)
            .ok_or_else(|| PackageError::new("document_not_found", "block not found"))?;
        if input.base_revision != block.revision {
            return Err(PackageError::new(
                "proposal_stale",
                "base revision does not match current block revision",
            ));
        }
        let key = Self::proposal_key(input.document_id, input.proposal_id);
        if let Some(existing) = store.get_json(&key) {
            return serde_json::from_value(existing)
                .map_err(|e| PackageError::new("invalid_input", e.to_string()));
        }
        let proposal = NoteProposal {
            id: input.proposal_id.to_owned(),
            document_id: input.document_id.to_owned(),
            block_id: input.block_id.to_owned(),
            author_id: input.author_id.to_owned(),
            version: 1,
            base_revision: block.revision,
            base_block_text: block.text.clone(),
            proposed_text: input.proposed_text.to_owned(),
            summary: input.summary.to_owned(),
            status: ProposalStatus::Pending,
            resolved_by: None,
            applied_block_revision: None,
        };
        let val = serde_json::to_value(&proposal)
            .map_err(|e| PackageError::new("invalid_input", e.to_string()))?;
        store.set_json_if_revision(&key, val, Some(0))?;
        Ok(proposal)
    }

    pub fn resolve<S: NoteStore>(
        store: &mut S,
        document_id: &str,
        proposal_id: &str,
        action: &str,
        expected_version: u64,
        actor_id: &str,
        role: AccessRole,
    ) -> Result<(SharedNote, NoteProposal), PackageError> {
        if role != AccessRole::Editor {
            return Err(PackageError::new("forbidden", "caller lacks edit access"));
        }
        let note_key = Self::note_key(document_id);
        let orig_note_val = store
            .get_json(&note_key)
            .ok_or_else(|| PackageError::new("document_not_found", "note not found"))?;
        let note_rev = store.get_revision(&note_key);
        let mut note: SharedNote = serde_json::from_value(orig_note_val.clone())
            .map_err(|e| PackageError::new("invalid_input", e.to_string()))?;
        let key = Self::proposal_key(document_id, proposal_id);
        let prop_rev = store.get_revision(&key);
        let mut proposal: NoteProposal = store
            .get_json(&key)
            .ok_or_else(|| PackageError::new("document_not_found", "proposal not found"))
            .and_then(|v| {
                serde_json::from_value(v)
                    .map_err(|e| PackageError::new("invalid_input", e.to_string()))
            })?;
        if proposal.version != expected_version {
            return Err(PackageError::new(
                "version_conflict",
                "expectedVersion does not match stored proposal version",
            ));
        }
        let block = note
            .blocks
            .iter_mut()
            .find(|b| b.id == proposal.block_id)
            .ok_or_else(|| PackageError::new("document_not_found", "block not found"))?;
        let mut note_changed = false;

        match action {
            "accept" => {
                if proposal.status != ProposalStatus::Pending {
                    return Err(PackageError::new(
                        "proposal_not_pending",
                        "proposal is not pending",
                    ));
                }
                if block.revision != proposal.base_revision {
                    return Err(PackageError::new(
                        "proposal_stale",
                        "block changed after proposal was created",
                    ));
                }
                block.revision += 1;
                block.text = proposal.proposed_text.clone();
                block.last_proposal_id = Some(proposal.id.clone());
                note.revision += 1;
                note_changed = true;
                proposal.version += 1;
                proposal.status = ProposalStatus::Accepted;
                proposal.resolved_by = Some(actor_id.to_owned());
                proposal.applied_block_revision = Some(block.revision);
            }
            "reject" => {
                if proposal.status != ProposalStatus::Pending {
                    return Err(PackageError::new(
                        "proposal_not_pending",
                        "proposal is not pending",
                    ));
                }
                proposal.version += 1;
                proposal.status = ProposalStatus::Rejected;
                proposal.resolved_by = Some(actor_id.to_owned());
            }
            "undo" => {
                if proposal.status != ProposalStatus::Accepted {
                    return Err(PackageError::new(
                        "nothing_to_undo",
                        "proposal has no accepted change to undo",
                    ));
                }
                if proposal.applied_block_revision != Some(block.revision)
                    || block.last_proposal_id.as_deref() != Some(proposal.id.as_str())
                {
                    return Err(PackageError::new(
                        "undo_conflict",
                        "a later edit modified the same block",
                    ));
                }
                block.revision += 1;
                block.text = proposal.base_block_text.clone();
                block.last_proposal_id = None;
                note.revision += 1;
                note_changed = true;
                proposal.version += 1;
                proposal.status = ProposalStatus::Undone;
                proposal.resolved_by = Some(actor_id.to_owned());
                proposal.applied_block_revision = Some(block.revision);
            }
            "redo" => {
                if proposal.status != ProposalStatus::Undone {
                    return Err(PackageError::new(
                        "nothing_to_undo",
                        "proposal is not undone",
                    ));
                }
                if proposal.applied_block_revision != Some(block.revision) {
                    return Err(PackageError::new(
                        "undo_conflict",
                        "block changed after undo",
                    ));
                }
                block.revision += 1;
                block.text = proposal.proposed_text.clone();
                block.last_proposal_id = Some(proposal.id.clone());
                note.revision += 1;
                note_changed = true;
                proposal.version += 1;
                proposal.status = ProposalStatus::Accepted;
                proposal.resolved_by = Some(actor_id.to_owned());
                proposal.applied_block_revision = Some(block.revision);
            }
            _ => {
                return Err(PackageError::new(
                    "invalid_input",
                    "unknown resolution action",
                ));
            }
        }

        let pval = serde_json::to_value(&proposal)
            .map_err(|e| PackageError::new("invalid_input", e.to_string()))?;
        if note_changed {
            let note_val = serde_json::to_value(&note)
                .map_err(|e| PackageError::new("invalid_input", e.to_string()))?;
            store.set_json_if_revision(&note_key, note_val, note_rev)?;
            if let Err(err) = store.set_json_if_revision(&key, pval, prop_rev) {
                store.set_json(&note_key, orig_note_val);
                return Err(err);
            }
        } else {
            store.set_json_if_revision(&key, pval, prop_rev)?;
        }
        Ok((note, proposal))
    }

    /// Migration from dataVersion 0 (0.1.0) to dataVersion 1 (0.1.1):
    /// writes schema marker while preserving all notes and proposals.
    pub fn migrate_to_v1<S: NoteStore>(store: &mut S) -> Result<usize, PackageError> {
        let count = store.list_prefix("proposal/").len();
        store.set_json(
            "meta/data_version",
            json!({ "version": 1, "migratedProposals": count }),
        );
        Ok(count)
    }

    pub fn delete_all_data<S: NoteStore>(store: &mut S) -> usize {
        let mut keys = store.list_prefix("note/");
        keys.extend(store.list_prefix("proposal/"));
        keys.extend(store.list_prefix("meta/"));
        let count = keys.len();
        for k in keys {
            store.delete_key(&k);
        }
        count
    }
}

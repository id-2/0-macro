//! Server module of `rox.session-handoff` (B15, adapted from bb `handoff` MIT).
//!
//! Transfers a selected turn range to another agent/provider or machine with
//! explicit user confirmation, full provenance linking back to the original
//! session, deterministic idempotency (zero duplicate sessions on replay or
//! lost response), and strict exclusion of credentials and unauthorized files.

pub mod document;
pub mod previous;
pub mod scrub;

#[cfg(test)]
mod test;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Mutex;

pub use document::{
    AttachmentRef, ExcludedItem, ExclusionReason, FoldedTurn, HandoffDocument, HandoffOrigin,
    HandoffPreview, HandoffRecord, HandoffStatus, build_handoff_preview, deterministic_handoff_id,
    deterministic_target_session_id,
};
pub use scrub::scrub_credentials;

pub const PACKAGE_ID: &str = "rox.session-handoff";
pub const VERSION: &str = "0.1.1";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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

#[derive(Clone, Debug)]
pub struct CreateTargetRequest {
    pub target_session_id: String,
    pub target_agent: String,
    pub target_machine: Option<String>,
    pub first_prompt: String,
    pub attachments: Vec<AttachmentRef>,
    pub origin: HandoffOrigin,
}

#[derive(Default)]
pub struct HandoffStore {
    records: Mutex<BTreeMap<String, HandoffRecord>>,
}

impl HandoffStore {
    pub fn get(&self, handoff_id: &str) -> Option<HandoffRecord> {
        self.records.lock().unwrap().get(handoff_id).cloned()
    }

    pub fn upsert(&self, rec: HandoffRecord) {
        self.records
            .lock()
            .unwrap()
            .insert(rec.handoff_id.clone(), rec);
    }

    pub fn find_by_target_session(&self, target_session_id: &str) -> Option<HandoffRecord> {
        self.records
            .lock()
            .unwrap()
            .values()
            .find(|r| r.target_session_id == target_session_id)
            .cloned()
    }

    pub fn list(&self) -> Vec<HandoffRecord> {
        self.records.lock().unwrap().values().cloned().collect()
    }

    pub fn clear_all(&self) -> usize {
        let mut guard = self.records.lock().unwrap();
        let len = guard.len();
        guard.clear();
        len
    }
}

pub trait HandoffHost {
    fn now_ms(&self) -> i64;
    fn user_id(&self) -> String;
    fn source_machine(&self) -> String;
    fn include_tool_output(&self) -> bool;
    fn max_document_chars(&self) -> usize;
    fn require_explicit_confirmation(&self) -> bool {
        true
    }
    fn load_turns(&self, source_session_id: &str) -> Result<Vec<FoldedTurn>, PackageError>;
    fn can_open_attachment(&self, attachment_id: &str) -> bool;
    /// Creates the target session with a deterministic `target_session_id`.
    /// If `target_session_id` already exists (HTTP 409 on retry after a lost
    /// response), returns `Ok(existing_target_session_id)` idempotently!
    fn create_target_session(&self, req: CreateTargetRequest) -> Result<String, PackageError>;
    fn target_turn_finished(&self, target_session_id: &str) -> Option<bool>;
    fn store(&self) -> &HandoffStore;
}

pub struct SessionHandoff;

impl SessionHandoff {
    pub const HANDLERS: &'static [&'static str] = &[
        "toolHandoffPreview",
        "toolHandoffStart",
        "onTargetTurnFinished",
    ];

    pub fn call_tool<H: HandoffHost>(
        host: &H,
        contribution_id: &str,
        input: &Value,
    ) -> Result<Value, PackageError> {
        match contribution_id {
            "session-handoff-preview" => Self::tool_preview(host, input),
            "session-handoff-start" => Self::tool_start(host, input),
            other => Err(PackageError::new(
                "not_found",
                format!("unknown tool {other}"),
            )),
        }
    }

    fn parse_params(
        input: &Value,
    ) -> Result<(String, u32, u32, String, Option<String>), PackageError> {
        let source_session_id = input
            .get("sourceSessionId")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| PackageError::new("invalid_input", "sourceSessionId is required"))?
            .to_owned();
        let from_turn = input
            .get("fromTurn")
            .and_then(Value::as_u64)
            .ok_or_else(|| PackageError::new("invalid_input", "fromTurn is required"))?
            as u32;
        let to_turn = input
            .get("toTurn")
            .and_then(Value::as_u64)
            .ok_or_else(|| PackageError::new("invalid_input", "toTurn is required"))?
            as u32;
        if from_turn == 0 || to_turn < from_turn {
            return Err(PackageError::new(
                "invalid_input",
                "toTurn must be >= fromTurn and >= 1",
            ));
        }
        let target_agent = input
            .get("targetAgent")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| PackageError::new("invalid_input", "targetAgent is required"))?
            .to_owned();
        let target_machine = input
            .get("targetMachine")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned);
        Ok((
            source_session_id,
            from_turn,
            to_turn,
            target_agent,
            target_machine,
        ))
    }

    fn tool_preview<H: HandoffHost>(host: &H, input: &Value) -> Result<Value, PackageError> {
        let (source_session_id, from_turn, to_turn, target_agent, target_machine) =
            Self::parse_params(input)?;
        let turns = host.load_turns(&source_session_id)?;
        let preview = build_handoff_preview(
            &source_session_id,
            &host.source_machine(),
            &turns,
            from_turn,
            to_turn,
            &target_agent,
            target_machine.as_deref(),
            host.include_tool_output(),
            host.max_document_chars(),
            |att_id| host.can_open_attachment(att_id),
        )?;
        Ok(json!(preview))
    }

    fn tool_start<H: HandoffHost>(host: &H, input: &Value) -> Result<Value, PackageError> {
        let confirmed = input
            .get("confirmed")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if host.require_explicit_confirmation() && !confirmed {
            return Err(PackageError::new(
                "confirmation_required",
                "explicit user confirmation is required before starting handoff",
            ));
        }
        let (source_session_id, from_turn, to_turn, target_agent, target_machine) =
            Self::parse_params(input)?;
        let handoff_id = deterministic_handoff_id(
            &source_session_id,
            from_turn,
            to_turn,
            &target_agent,
            target_machine.as_deref(),
        );
        // Idempotent replay check: return existing record without creating a copy.
        if let Some(existing) = host.store().get(&handoff_id) {
            return Ok(json!({
                "alreadyHandedOff": true,
                "record": existing,
            }));
        }

        let turns = host.load_turns(&source_session_id)?;
        let preview = build_handoff_preview(
            &source_session_id,
            &host.source_machine(),
            &turns,
            from_turn,
            to_turn,
            &target_agent,
            target_machine.as_deref(),
            host.include_tool_output(),
            host.max_document_chars(),
            |att_id| host.can_open_attachment(att_id),
        )?;

        let origin = HandoffOrigin {
            kind: "handoff".to_owned(),
            source_session_id: source_session_id.clone(),
            source_machine: host.source_machine(),
            created_by: host.user_id(),
            handoff_id: preview.handoff_id.clone(),
        };

        let target_session_id = host.create_target_session(CreateTargetRequest {
            target_session_id: preview.target_session_id.clone(),
            target_agent: target_agent.clone(),
            target_machine: target_machine.clone(),
            first_prompt: preview.document.markdown.clone(),
            attachments: preview.document.attachments.clone(),
            origin: origin.clone(),
        })?;

        let record = HandoffRecord {
            handoff_id: preview.handoff_id,
            source_session_id,
            from_turn,
            to_turn,
            target_session_id,
            target_agent,
            target_machine,
            status: HandoffStatus::Created,
            excluded: preview.document.excluded,
            origin,
            created_at_ms: host.now_ms(),
        };
        host.store().upsert(record.clone());
        Ok(json!({
            "alreadyHandedOff": false,
            "record": record,
        }))
    }

    pub fn on_target_turn_finished<H: HandoffHost>(
        host: &H,
        target_session_id: &str,
        succeeded: bool,
    ) -> Result<bool, PackageError> {
        let Some(mut rec) = host.store().find_by_target_session(target_session_id) else {
            return Ok(false);
        };
        rec.status = if succeeded {
            HandoffStatus::PickedUp
        } else {
            HandoffStatus::Failed
        };
        host.store().upsert(rec);
        Ok(true)
    }

    /// Reconciles pending handoffs after extension re-enable.
    pub fn reconcile_on_enable<H: HandoffHost>(host: &H) -> usize {
        let mut updated = 0usize;
        for mut rec in host.store().list() {
            if rec.status == HandoffStatus::Created
                && let Some(succeeded) = host.target_turn_finished(&rec.target_session_id)
            {
                rec.status = if succeeded {
                    HandoffStatus::PickedUp
                } else {
                    HandoffStatus::Failed
                };
                host.store().upsert(rec);
                updated += 1;
            }
        }
        updated
    }

    pub fn delete_data<H: HandoffHost>(host: &H) -> usize {
        host.store().clear_all()
    }
}

//! Turn-range capture, size-budgeted document builder, attachment ACL filter,
//! and deterministic handoff/target session IDs for `rox.session-handoff`.

use super::PackageError;
use super::scrub::scrub_credentials;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HandoffStatus {
    Previewed,
    Confirmed,
    Created,
    PickedUp,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExclusionReason {
    Credential,
    NoAccess,
    TooLarge,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExcludedItem {
    pub kind: String,
    pub label: String,
    pub reason: ExclusionReason,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentRef {
    pub id: String,
    pub name: String,
    pub mime_type: String,
    pub uri: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FoldedTurn {
    pub turn: u32,
    pub user_text: String,
    pub assistant_text: String,
    pub tool_summary: Option<String>,
    pub attachments: Vec<AttachmentRef>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HandoffOrigin {
    pub kind: String,
    pub source_session_id: String,
    pub source_machine: String,
    pub created_by: String,
    pub handoff_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HandoffDocument {
    pub markdown: String,
    pub included_turns: Vec<u32>,
    pub attachments: Vec<AttachmentRef>,
    pub excluded: Vec<ExcludedItem>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HandoffPreview {
    pub handoff_id: String,
    pub target_session_id: String,
    pub source_session_id: String,
    pub from_turn: u32,
    pub to_turn: u32,
    pub target_agent: String,
    pub target_machine: Option<String>,
    pub document: HandoffDocument,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HandoffRecord {
    pub handoff_id: String,
    pub source_session_id: String,
    pub from_turn: u32,
    pub to_turn: u32,
    pub target_session_id: String,
    pub target_agent: String,
    pub target_machine: Option<String>,
    pub status: HandoffStatus,
    pub excluded: Vec<ExcludedItem>,
    pub origin: HandoffOrigin,
    pub created_at_ms: i64,
}

/// Deterministic 128-bit FNV-1a derived ID formatted as a stable handoff key.
pub fn deterministic_handoff_id(
    source_session_id: &str,
    from_turn: u32,
    to_turn: u32,
    target_agent: &str,
    target_machine: Option<&str>,
) -> String {
    let input = format!(
        "rox.session-handoff:v1:{source_session_id}:{from_turn}:{to_turn}:{target_agent}:{}",
        target_machine.unwrap_or("default")
    );
    format!("ho-{:032x}", fnv1a_128(input.as_bytes()))
}

pub fn deterministic_target_session_id(handoff_id: &str) -> String {
    format!("sess-ho-{:016x}", fnv1a_128(handoff_id.as_bytes()) as u64)
}

fn fnv1a_128(bytes: &[u8]) -> u128 {
    let mut hash: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    for &b in bytes {
        hash ^= u128::from(b);
        hash = hash.wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b);
    }
    hash
}

#[allow(clippy::too_many_arguments)]
pub fn build_handoff_preview<F>(
    source_session_id: &str,
    source_machine: &str,
    turns: &[FoldedTurn],
    from_turn: u32,
    to_turn: u32,
    target_agent: &str,
    target_machine: Option<&str>,
    include_tool_output: bool,
    max_chars: usize,
    can_open_attachment: F,
) -> Result<HandoffPreview, PackageError>
where
    F: Fn(&str) -> bool,
{
    let selected: Vec<&FoldedTurn> = turns
        .iter()
        .filter(|t| t.turn >= from_turn && t.turn <= to_turn)
        .collect();
    if selected.is_empty() {
        return Err(PackageError::new(
            "invalid_input",
            format!("no turns found in range {from_turn}..={to_turn}"),
        ));
    }

    let mut excluded: Vec<ExcludedItem> = Vec::new();
    let mut attachments: Vec<AttachmentRef> = Vec::new();
    let mut rendered_turns: Vec<(u32, String)> = Vec::new();

    for t in &selected {
        let (user_clean, mut ex_u) = scrub_credentials(&t.user_text, t.turn);
        let (asst_clean, mut ex_a) = scrub_credentials(&t.assistant_text, t.turn);
        excluded.append(&mut ex_u);
        excluded.append(&mut ex_a);

        let mut block = format!(
            "## Turn {}\nUser: {}\nAssistant: {}\n",
            t.turn, user_clean, asst_clean
        );
        if include_tool_output && let Some(tool) = &t.tool_summary {
            let (tool_clean, mut ex_t) = scrub_credentials(tool, t.turn);
            excluded.append(&mut ex_t);
            block.push_str(&format!("Tools: {tool_clean}\n"));
        }

        for att in &t.attachments {
            if can_open_attachment(&att.id) {
                attachments.push(att.clone());
            } else {
                excluded.push(ExcludedItem {
                    kind: "attachment".to_owned(),
                    label: att.name.clone(),
                    reason: ExclusionReason::NoAccess,
                });
            }
        }
        rendered_turns.push((t.turn, block));
    }

    let header = format!(
        "# Session Handoff\nSource session: {source_session_id}\nSource machine: {source_machine}\nRange: turns {from_turn}-{to_turn}\n\n"
    );
    let mut markdown = header.clone();
    let total_len: usize = header.chars().count()
        + rendered_turns
            .iter()
            .map(|(_, b)| b.chars().count())
            .sum::<usize>();

    let mut included_turns = Vec::new();
    if total_len <= max_chars || rendered_turns.len() <= 2 {
        for (tn, b) in &rendered_turns {
            included_turns.push(*tn);
            markdown.push_str(b);
        }
    } else {
        // Keep opening turn and recent tail, drop middle turns to stay within budget.
        let (first_num, first_block) = &rendered_turns[0];
        let (last_num, last_block) = &rendered_turns[rendered_turns.len() - 1];
        included_turns.push(*first_num);
        markdown.push_str(first_block);
        let middle = &rendered_turns[1..rendered_turns.len() - 1];
        let mut budget_left = max_chars
            .saturating_sub(markdown.chars().count())
            .saturating_sub(last_block.chars().count());
        let mut tail_kept: Vec<(u32, String)> = Vec::new();
        for (tn, b) in middle.iter().rev() {
            if b.chars().count() <= budget_left {
                budget_left -= b.chars().count();
                tail_kept.push((*tn, b.clone()));
            } else {
                excluded.push(ExcludedItem {
                    kind: "turn".to_owned(),
                    label: format!("turn-{tn}"),
                    reason: ExclusionReason::TooLarge,
                });
            }
        }
        tail_kept.reverse();
        for (tn, b) in tail_kept {
            included_turns.push(tn);
            markdown.push_str(&b);
        }
        included_turns.push(*last_num);
        markdown.push_str(last_block);
    }

    let handoff_id = deterministic_handoff_id(
        source_session_id,
        from_turn,
        to_turn,
        target_agent,
        target_machine,
    );
    let target_session_id = deterministic_target_session_id(&handoff_id);

    Ok(HandoffPreview {
        handoff_id,
        target_session_id,
        source_session_id: source_session_id.to_owned(),
        from_turn,
        to_turn,
        target_agent: target_agent.to_owned(),
        target_machine: target_machine.map(str::to_owned),
        document: HandoffDocument {
            markdown,
            included_turns,
            attachments,
            excluded,
        },
    })
}

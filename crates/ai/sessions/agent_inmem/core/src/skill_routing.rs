//! Loading the user's skills a turn needs: what a session has loaded, and
//! where loaded skills sit in the turn's context.

use std::time::Duration;

use agent_loop::types::{ChatMessage, ChatMessageContent, Role};
use skills_core::selection::{LoadedSkill, render_loaded};
use skills_registry_core::models::SkillSessionState;
use uuid::Uuid;

#[cfg(test)]
mod test;

pub use crate::experiments::AUTO_SKILLS_FLAG as AUTO_SKILLS;

/// Most skills one session keeps loaded; the oldest go first.
pub const SKILLS_PER_SESSION: usize = 8;

/// How long a session's in-memory turn state outlives its last turn.
pub const SESSION_IDLE: Duration = Duration::from_secs(24 * 60 * 60);

/// The ids of every skill a session's durable journal holds loaded, so
/// routing does not ask about them again.
pub fn loaded_ids(state: &SkillSessionState) -> Vec<Uuid> {
    state
        .loaded_skills
        .iter()
        .map(|skill| skill.skill_id)
        .collect()
}

/// The routed skills in effect for a session, each with the request (the user
/// message, counted from 0) that loaded it, read from the skills registry's
/// durable session journal: a skill stays in effect across turns and restarts
/// without being routed again, at the revision it was loaded with, and sits
/// in the same place on every turn. A skill the user switched off drops out
/// at once. Keeps the newest [`SKILLS_PER_SESSION`]; skills loaded explicitly
/// (with no request) reached the model through their tool call instead.
///
/// `routed_now` carries this turn's routing scores; a skill loaded by an
/// earlier turn already cleared the load threshold, and counts as certain.
pub fn routed_skills(
    state: &SkillSessionState,
    routed_now: &[LoadedSkill],
) -> Vec<(usize, LoadedSkill)> {
    let mut routed: Vec<(usize, LoadedSkill)> = state
        .effective_skills
        .iter()
        .filter_map(|skill| {
            let request = usize::try_from(skill.request_index?).ok()?;
            let score = routed_now
                .iter()
                .find(|now| now.id == skill.skill_id)
                .map_or(1.0, |now| now.score);
            Some((
                request,
                LoadedSkill {
                    id: skill.skill_id,
                    name: skill.title.clone(),
                    score,
                    content: skill.markdown_body.clone(),
                },
            ))
        })
        .collect();
    let excess = routed.len().saturating_sub(SKILLS_PER_SESSION);
    routed.drain(..excess);
    routed
}

/// Append each loaded skill to the user message that loaded it, as one
/// `<loaded_skills>` block per message. Only the model's copy of the context
/// changes; the session log keeps what the user wrote.
pub fn inject(messages: &mut [ChatMessage], loaded: &[(usize, LoadedSkill)]) {
    let requests = messages
        .iter_mut()
        .filter(|message| message.role == Role::User)
        .enumerate();
    for (request, message) in requests {
        let skills: Vec<LoadedSkill> = loaded
            .iter()
            .filter(|(at, _)| *at == request)
            .map(|(_, skill)| skill.clone())
            .collect();
        if skills.is_empty() {
            continue;
        }
        if let ChatMessageContent::Text(text) = &mut message.content {
            text.push_str("\n\n");
            text.push_str(&render_loaded(&skills));
        }
    }
}

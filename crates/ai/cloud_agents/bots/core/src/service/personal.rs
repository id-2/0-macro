//! What Rox decides for a personal bot: its model, its runtime, and the form
//! of its handle. The repository enforces the rules that need the owner's
//! other bots: the limit and the handle being free.

use super::*;
use crate::models::{PERSONAL_BOT_MODEL, runs_on_built_in_runtime};

/// Settle a create request that makes a personal bot. The model it names is
/// ignored.
pub(super) fn settle_create(req: &mut CreateAgentRequest) -> Result<(), BotError> {
    if req.team_id.is_some() || !runs_on_built_in_runtime(&req.harness) {
        return Ok(());
    }
    req.handle = personal_handle(&req.handle, None)?;
    req.default_model = PERSONAL_BOT_MODEL.to_owned();
    Ok(())
}

/// Settle a replacement that keeps or makes the agent a personal bot. The
/// model it names is ignored, and a personal bot stays on its runtime. Giving
/// it to a team makes it a team agent, which takes both from the request.
pub(super) fn settle_update(current: &Agent, req: &mut UpdateAgentRequest) -> Result<(), BotError> {
    if req.team_id.is_some() {
        return Ok(());
    }
    if current.personal {
        req.harness = current.harness.clone();
        req.harness_id = None;
    }
    if !runs_on_built_in_runtime(&req.harness) {
        return Ok(());
    }
    let kept_handle = current.personal.then_some(current.bot.handle.as_str());
    req.handle = personal_handle(&req.handle, kept_handle)?;
    req.default_model = PERSONAL_BOT_MODEL.to_owned();
    Ok(())
}

/// Refuse a patch that chooses a personal bot's model or runtime.
pub(super) fn refuse_runtime_choice(
    current: &Agent,
    req: &PatchAgentRequest,
) -> Result<(), BotError> {
    if current.personal && (req.default_model.is_some() || req.harness.is_some()) {
        return Err(BotError::BadRequest(
            "Rox chooses the model and runtime of a personal bot".to_owned(),
        ));
    }
    Ok(())
}

/// A personal bot's handle in lowercase, refused when it is a built-in
/// agent's. `kept` is the handle a personal bot already has: saving it again
/// is allowed even if a built-in agent took the name since.
pub(super) fn personal_handle(handle: &str, kept: Option<&str>) -> Result<String, BotError> {
    let handle = handle.to_ascii_lowercase();
    let is_kept = kept.is_some_and(|kept| kept.eq_ignore_ascii_case(&handle));
    if !is_kept && bot_id::system_bot_by_handle(&handle).is_some() {
        return Err(BotError::BadRequest(format!(
            "@{handle} is reserved for a built-in agent"
        )));
    }
    Ok(handle)
}

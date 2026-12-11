//! Automatic retitling, manual-title preservation, and explicit pin logic.

use crate::conversation_titles::host::{Host, ModelRequest, TitleScope};
use crate::conversation_titles::parse::parse_model_response;
use crate::conversation_titles::prompt::{frame_messages, system_prompt};
use crate::conversation_titles::{META_PREFIX, PackageError, SEEN_PREFIX};
use serde::{Deserialize, Serialize};

/// Provenance of a conversation's title.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TitleSource {
    Generated,
    User,
}

/// Stored metadata per conversation under `title-meta/<session_id>`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TitleMeta {
    pub session_id: String,
    pub source: TitleSource,
    pub last_generated_title: Option<String>,
    pub updated_at: String,
}

/// Outcome of `retitle_conversation`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "kebab-case")]
pub enum RetitleOutcome {
    Renamed { previous: String, title: String },
    Unchanged { title: String },
    SkippedManual { title: String },
    SkippedScope,
    SkippedBelowMinPrompts,
    AlreadyProcessed,
    Ignored,
}

fn meta_key(session_id: &str) -> String {
    format!("{META_PREFIX}{session_id}")
}

fn seen_key(session_id: &str, event_id: &str) -> String {
    format!("{SEEN_PREFIX}{session_id}/{event_id}")
}

/// Records that `session_id`'s current title was generated automatically.
pub async fn seed_generated_title<H: Host>(
    host: &H,
    session_id: &str,
    title: &str,
) -> Result<TitleMeta, PackageError> {
    let meta = TitleMeta {
        session_id: session_id.to_owned(),
        source: TitleSource::Generated,
        last_generated_title: Some(title.to_owned()),
        updated_at: host.now_iso(),
    };
    let val = serde_json::to_value(&meta)
        .map_err(|e| PackageError::new("host_unavailable", "serialize", format!("{e}")))?;
    host.storage_set(&meta_key(session_id), val).await?;
    Ok(meta)
}

/// Explicitly pins a conversation's title as user-managed ("Keep this title").
pub async fn pin_title<H: Host>(host: &H, session_id: &str) -> Result<TitleMeta, PackageError> {
    let meta = TitleMeta {
        session_id: session_id.to_owned(),
        source: TitleSource::User,
        last_generated_title: None,
        updated_at: host.now_iso(),
    };
    let val = serde_json::to_value(&meta)
        .map_err(|e| PackageError::new("host_unavailable", "serialize", format!("{e}")))?;
    host.storage_set(&meta_key(session_id), val).await?;
    Ok(meta)
}

async fn load_meta<H: Host>(host: &H, session_id: &str) -> Result<Option<TitleMeta>, PackageError> {
    let Some(stored) = host.storage_get(&meta_key(session_id)).await? else {
        return Ok(None);
    };
    let meta = serde_json::from_value::<TitleMeta>(stored.value)
        .map_err(|e| PackageError::new("host_unavailable", "corrupt_meta", format!("{e}")))?;
    Ok(Some(meta))
}

/// Determines whether the conversation's title is manually edited / pinned.
/// Returns `true` if:
/// 1. Core says `title_is_generated == false`, OR
/// 2. Extension metadata recorded `TitleSource::User`, OR
/// 3. Extension metadata recorded a `last_generated_title` that differs from the
///    current title (meaning the user renamed it out-of-band!).
fn is_manual_title(current_title: &str, core_generated: bool, meta: Option<&TitleMeta>) -> bool {
    if !core_generated {
        return true;
    }
    if let Some(m) = meta {
        if m.source == TitleSource::User {
            return true;
        }
        if let Some(last) = &m.last_generated_title
            && last != current_title
        {
            return true;
        }
    }
    false
}

/// Updates a conversation's title on topic change via `model.call` + `sessions.rename`.
///
/// Guarantees:
/// - Manually edited or pinned titles are NEVER overwritten and trigger **0 model calls**.
///   When `explicit_refresh == true`, returns `Err(title_pinned)`.
///   When `explicit_refresh == false`, returns `Ok(RetitleOutcome::SkippedManual { title })`.
/// - Inputs larger than `max_input_bytes` are rejected (`input_too_large`) without truncation.
/// - Same-title responses skip `sessions.rename`.
/// - Events with the same `(session_id, event_id)` run at most once.
pub async fn retitle_conversation<H: Host>(
    host: &H,
    session_id: &str,
    event_id: Option<&str>,
    explicit_refresh: bool,
) -> Result<RetitleOutcome, PackageError> {
    if !host.has_capability("sessions.read")
        || !host.has_capability("sessions.write")
        || !host.has_capability("model.call")
    {
        return Err(PackageError::new(
            "permission_denied",
            "permission_denied",
            "sessions.read, sessions.write, and model.call are required",
        ));
    }

    if let Some(eid) = event_id
        && host
            .storage_get(&seen_key(session_id, eid))
            .await?
            .is_some()
    {
        return Ok(RetitleOutcome::AlreadyProcessed);
    }

    let cfg = host.config();
    let info = host.get_conversation(session_id).await?;

    if !explicit_refresh && cfg.scope == TitleScope::ClassicChats && !info.is_classic_chat {
        return Ok(RetitleOutcome::SkippedScope);
    }

    let meta = load_meta(host, session_id).await?;
    if is_manual_title(&info.title, info.title_is_generated, meta.as_ref()) {
        // Persist manual status if detected out-of-band so future checks stay fast.
        if meta.as_ref().is_none_or(|m| m.source != TitleSource::User) {
            let _ = pin_title(host, session_id).await;
        }
        if explicit_refresh {
            return Err(PackageError::new(
                "forbidden",
                "title_pinned",
                "this title was set manually and is never overwritten",
            ));
        }
        return Ok(RetitleOutcome::SkippedManual { title: info.title });
    }

    if info.user_prompts.is_empty() {
        return Ok(RetitleOutcome::Ignored);
    }
    if !explicit_refresh && info.user_prompts.len() < cfg.min_prompts_before_retitle {
        return Ok(RetitleOutcome::SkippedBelowMinPrompts);
    }

    let current_anchor = if info.title.trim().is_empty() {
        None
    } else {
        Some(info.title.as_str())
    };
    let framed = frame_messages(&info.user_prompts, current_anchor);
    if framed.len() > cfg.max_input_bytes {
        return Err(PackageError::new(
            "invalid_input",
            "input_too_large",
            format!(
                "framed prompt bytes ({}) exceed max_input_bytes ({})",
                framed.len(),
                cfg.max_input_bytes
            ),
        ));
    }

    let response = host
        .model_complete(ModelRequest {
            session_id: session_id.to_owned(),
            system: system_prompt(&cfg, current_anchor.is_some()),
            input: framed,
            max_output_tokens: cfg.max_output_tokens,
            timeout_ms: cfg.timeout_ms,
        })
        .await?;
    let next_title = parse_model_response(&response)?;

    if let Some(eid) = event_id {
        host.storage_set(&seen_key(session_id, eid), serde_json::json!(true))
            .await?;
    }

    if next_title == info.title {
        seed_generated_title(host, session_id, &info.title).await?;
        return Ok(RetitleOutcome::Unchanged { title: info.title });
    }

    host.rename_session(session_id, &next_title).await?;
    seed_generated_title(host, session_id, &next_title).await?;
    Ok(RetitleOutcome::Renamed {
        previous: info.title,
        title: next_title,
    })
}

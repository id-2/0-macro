//! Redacting allowlist projection of the session journal (`sessions.journal`, contract section 19)
//! and ACL-scoped session search (`sessions.search`, D02).
//!
//! Security invariants:
//! - Extensions NEVER receive raw `agent_session_log` frames (`rawInput`, `rawOutput`, `_meta`,
//!   held approval arguments, `env`/`headers`/`authorization` keys, or raw attachment bodies).
//! - All kept prose is scrubbed across all 7 secret classes (`bearer`, `rox_token`, `provider_key`,
//!   `private_key`, `jwt`, `url_secret`, `high_entropy`).
//! - Own-package `ext__<package>__*` tool results and the 8 management tools keep scrubbed text
//!   only for the owning package; other packages' tool results are stripped completely.
//! - `sessions.search` filters strictly by caller ACL (`entity_access`) AND active `sessions.read`
//!   grant scope BEFORE matching, counting, or generating autocomplete suggestions: zero cross-scope leak.

use crate::domain::authority::capability::{Capability, ObjectKind, Target};
use crate::domain::authority::decide::{Broker, Decision};
use crate::domain::authority::ids::{PackageId, TeamId};
use crate::domain::authority::model::Actor;
use crate::domain::models::{ErrorCode, MANAGEMENT_TOOLS};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use uuid::Uuid;

/// Secret classes recognized by the journal scrubber (contract section 19).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RedactionClass {
    /// `Bearer <token>`
    Bearer,
    /// `mhns_` Rox tokens.
    RoxToken,
    /// Provider API keys (`sk-`, `sk-ant-`, `ghp_`, `gho_`, `github_pat_`, `xoxb-`, `xoxp-`, `AKIA`, `ASIA`).
    ProviderKey,
    /// PEM private key blocks.
    PrivateKey,
    /// JWT tokens (`header.payload.sig` with JSON header).
    Jwt,
    /// Userinfo or sensitive query parameters in URLs.
    UrlSecret,
    /// High-entropy hex/base64 runs (>= 32 chars, > 4.0 bits/char).
    HighEntropy,
    /// Stripped structural fields (`rawInput`, `rawOutput`, `_meta`, `env`, `headers`, attachment bodies).
    StructuralField,
}

impl RedactionClass {
    /// Wire marker token inserted in place of a scrubbed value.
    #[must_use]
    pub fn marker(self) -> &'static str {
        match self {
            Self::Bearer => "[redacted:bearer]",
            Self::RoxToken => "[redacted:rox_token]",
            Self::ProviderKey => "[redacted:provider_key]",
            Self::PrivateKey => "[redacted:private_key]",
            Self::Jwt => "[redacted:jwt]",
            Self::UrlSecret => "[redacted:url_secret]",
            Self::HighEntropy => "[redacted:high_entropy]",
            Self::StructuralField => "[redacted:structural]",
        }
    }
}

/// Kind of a projected journal entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectedEntryKind {
    /// User prompt text.
    UserPrompt,
    /// Agent message text.
    AgentMessage,
    /// Agent thought / reasoning summary.
    AgentThought,
    /// Session plan entries.
    Plan,
    /// Tool call metadata (never `rawInput`).
    ToolCall,
    /// Tool result (stripped except own-package / management tools, always scrubbed).
    ToolResult,
    /// Permission decision frame.
    Permission,
    /// Elicitation frame (payload stripped).
    Elicitation,
    /// Lifecycle frame.
    Lifecycle,
}

/// Metadata-only attachment projection (never carries raw bytes).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectedAttachment {
    /// File name.
    pub name: String,
    /// MIME type.
    pub mime: String,
    /// Byte length.
    pub bytes: u64,
}

/// One plan entry kept in the projection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectedPlanEntry {
    /// Stable entry key.
    pub key: String,
    /// Scrubbed title.
    pub title: String,
    /// Status string.
    pub status: String,
}

/// Raw internal journal frame read from `agent_session_log` (never returned to extensions directly).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawJournalFrame {
    /// Log row id.
    pub entry_id: Uuid,
    /// Timestamp.
    pub at: DateTime<Utc>,
    /// Turn number.
    pub turn: u32,
    /// Frame kind.
    pub kind: ProjectedEntryKind,
    /// Optional tool call id.
    pub tool_call_id: Option<String>,
    /// Optional parent tool call id (for subagent hierarchy).
    pub parent_tool_call_id: Option<String>,
    /// Optional tool name.
    pub tool_name: Option<String>,
    /// Optional tool kind.
    pub tool_kind: Option<String>,
    /// Optional status string.
    pub status: Option<String>,
    /// Prose text (user prompt, agent message, thought, or tool result text).
    pub text: Option<String>,
    /// Plan entries if `kind == Plan`.
    pub plan_entries: Vec<ProjectedPlanEntry>,
    /// Attachment metadata (raw bodies are ignored by projection).
    pub attachments: Vec<ProjectedAttachment>,
    /// Whether raw tool arguments (`rawInput`) were present on the raw frame.
    pub has_raw_input: bool,
    /// Whether raw tool output (`rawOutput` or diff/terminal/image blocks) was present.
    pub has_raw_output: bool,
    /// Whether vendor `_meta` object was present.
    pub has_vendor_meta: bool,
    /// Whether held approval arguments were present.
    pub has_approval_args: bool,
    /// Whether `env`/`headers`/`authorization` keys were present.
    pub has_env_or_headers: bool,
}

/// Allowlisted journal entry returned to an extension. Contains no `rawInput`, `rawOutput`,
/// `_meta`, `env`, `headers`, `authorization`, or attachment bodies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectedEntry {
    /// Log row id.
    pub entry_id: Uuid,
    /// Timestamp.
    pub at: DateTime<Utc>,
    /// Turn number.
    pub turn: u32,
    /// Frame kind.
    pub kind: ProjectedEntryKind,
    /// Tool call id if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    /// Parent tool call id if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_tool_call_id: Option<String>,
    /// Tool name if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_name: Option<String>,
    /// Tool kind if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_kind: Option<String>,
    /// Status if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// Scrubbed text when allowed for this entry kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Scrubbed plan entries.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plan_entries: Vec<ProjectedPlanEntry>,
    /// Metadata-only attachments.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<ProjectedAttachment>,
    /// Redaction counts per class.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub redactions: BTreeMap<RedactionClass, usize>,
}

/// Project raw journal frames through the strict allowlist and secret scrubber for `caller_package`.
#[must_use]
pub fn project_journal(
    caller_package: &PackageId,
    frames: &[RawJournalFrame],
) -> Vec<ProjectedEntry> {
    let own_prefix = format!(
        "ext__{}__",
        caller_package.as_str().replace(['.', '-'], "_")
    );
    frames
        .iter()
        .map(|frame| project_one(frame, &own_prefix))
        .collect()
}

fn project_one(frame: &RawJournalFrame, own_tool_prefix: &str) -> ProjectedEntry {
    let mut redactions = BTreeMap::new();
    let stripped_structural = usize::from(frame.has_raw_input)
        + usize::from(frame.has_raw_output)
        + usize::from(frame.has_vendor_meta)
        + usize::from(frame.has_approval_args)
        + usize::from(frame.has_env_or_headers);
    if stripped_structural > 0 {
        *redactions
            .entry(RedactionClass::StructuralField)
            .or_insert(0) += stripped_structural;
    }

    let keep_text = match frame.kind {
        ProjectedEntryKind::UserPrompt
        | ProjectedEntryKind::AgentMessage
        | ProjectedEntryKind::AgentThought
        | ProjectedEntryKind::Lifecycle => true,
        ProjectedEntryKind::ToolResult => frame.tool_name.as_deref().is_some_and(|name| {
            name.starts_with(own_tool_prefix)
                || MANAGEMENT_TOOLS.iter().any(|(tool, _)| *tool == name)
        }),
        ProjectedEntryKind::ToolCall
        | ProjectedEntryKind::Plan
        | ProjectedEntryKind::Permission
        | ProjectedEntryKind::Elicitation => false,
    };

    let text = if keep_text {
        frame.text.as_deref().map(|raw| {
            let (scrubbed, counts) = scrub_secrets(raw);
            merge_counts(&mut redactions, counts);
            scrubbed
        })
    } else {
        if frame.text.is_some() {
            *redactions
                .entry(RedactionClass::StructuralField)
                .or_insert(0) += 1;
        }
        None
    };

    let plan_entries = frame
        .plan_entries
        .iter()
        .map(|entry| {
            let (title, counts) = scrub_secrets(&entry.title);
            merge_counts(&mut redactions, counts);
            ProjectedPlanEntry {
                key: entry.key.clone(),
                title,
                status: entry.status.clone(),
            }
        })
        .collect();

    ProjectedEntry {
        entry_id: frame.entry_id,
        at: frame.at,
        turn: frame.turn,
        kind: frame.kind,
        tool_call_id: frame.tool_call_id.clone(),
        parent_tool_call_id: frame.parent_tool_call_id.clone(),
        tool_name: frame.tool_name.clone(),
        tool_kind: frame.tool_kind.clone(),
        status: frame.status.clone(),
        text,
        plan_entries,
        attachments: frame.attachments.clone(),
        redactions,
    }
}

fn merge_counts(dst: &mut BTreeMap<RedactionClass, usize>, src: BTreeMap<RedactionClass, usize>) {
    for (class, n) in src {
        if n > 0 {
            *dst.entry(class).or_insert(0) += n;
        }
    }
}

/// Scrub all 7 secret classes from arbitrary text, returning `(scrubbed_text, counts_per_class)`.
#[must_use]
pub fn scrub_secrets(input: &str) -> (String, BTreeMap<RedactionClass, usize>) {
    let mut counts = BTreeMap::new();
    let mut text = input.to_owned();

    // 1. PEM private keys (multi-line blocks).
    text = scrub_pem_blocks(&text, &mut counts);
    // 2. Bearer tokens (`Bearer <tok>`).
    text = scrub_bearer(&text, &mut counts);
    // 3. URL secrets (userinfo `://user:pass@` and sensitive query params).
    text = scrub_url_secrets(&text, &mut counts);
    // 4. Token-level scan: rox_token, provider_key, jwt, high_entropy.
    text = scrub_tokens(&text, &mut counts);

    (text, counts)
}

fn scrub_pem_blocks(input: &str, counts: &mut BTreeMap<RedactionClass, usize>) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("-----BEGIN ") {
        out.push_str(&rest[..start]);
        let after_start = &rest[start..];
        if let Some(header_end) = after_start.find("PRIVATE KEY-----") {
            let search_from = header_end + "PRIVATE KEY-----".len();
            if let Some(end_rel) = after_start[search_from..].find("-----END ") {
                let end_block = &after_start[search_from + end_rel..];
                if let Some(footer_end) = end_block.find("-----") {
                    let after_first = &end_block[footer_end + 5..];
                    if let Some(footer_close) = after_first.find("-----") {
                        let consumed = search_from + end_rel + footer_end + 5 + footer_close + 5;
                        out.push_str(RedactionClass::PrivateKey.marker());
                        *counts.entry(RedactionClass::PrivateKey).or_insert(0) += 1;
                        rest = &after_start[consumed..];
                        continue;
                    }
                }
            }
            // Unclosed PEM private key: scrub to end of input.
            out.push_str(RedactionClass::PrivateKey.marker());
            *counts.entry(RedactionClass::PrivateKey).or_insert(0) += 1;
            return out;
        }
        out.push_str("-----BEGIN ");
        rest = &after_start["-----BEGIN ".len()..];
    }
    out.push_str(rest);
    out
}

fn scrub_bearer(input: &str, counts: &mut BTreeMap<RedactionClass, usize>) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if i + 7 <= bytes.len() && input[i..i + 7].eq_ignore_ascii_case("bearer ") {
            let mut j = i + 7;
            while j < bytes.len() && bytes[j] == b' ' {
                j += 1;
            }
            let tok_start = j;
            while j < bytes.len()
                && !bytes[j].is_ascii_whitespace()
                && !matches!(bytes[j], b'"' | b'\'' | b',' | b')' | b']' | b'}' | b';')
            {
                j += 1;
            }
            if j - tok_start >= 6 {
                out.push_str(RedactionClass::Bearer.marker());
                *counts.entry(RedactionClass::Bearer).or_insert(0) += 1;
                i = j;
                continue;
            }
        }
        let ch = input[i..].chars().next().expect("valid utf8 boundary");
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn scrub_url_secrets(input: &str, counts: &mut BTreeMap<RedactionClass, usize>) -> String {
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    let bytes = input.as_bytes();
    while i < bytes.len() {
        let is_scheme = input[i..].starts_with("https://") || input[i..].starts_with("http://");
        if is_scheme {
            let mut j = i;
            while j < bytes.len()
                && !bytes[j].is_ascii_whitespace()
                && !matches!(bytes[j], b'"' | b'\'' | b')' | b']' | b'>' | b',')
            {
                j += 1;
            }
            let raw_url = &input[i..j];
            let (cleaned, changed) = scrub_one_url(raw_url);
            if changed > 0 {
                *counts.entry(RedactionClass::UrlSecret).or_insert(0) += changed;
            }
            out.push_str(&cleaned);
            i = j;
            continue;
        }
        let ch = input[i..].chars().next().expect("valid utf8 boundary");
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn scrub_one_url(raw: &str) -> (String, usize) {
    let mut changed = 0usize;
    let mut result = raw.to_owned();

    // Strip userinfo (`scheme://user:pass@host`).
    if let Some(scheme_pos) = result.find("://") {
        let after_scheme = scheme_pos + 3;
        let authority_end = result[after_scheme..]
            .find(['/', '?', '#'])
            .map_or(result.len(), |offset| after_scheme + offset);
        if let Some(at_rel) = result[after_scheme..authority_end].rfind('@') {
            let at_pos = after_scheme + at_rel;
            let mut rebuilt = String::with_capacity(result.len());
            rebuilt.push_str(&result[..after_scheme]);
            rebuilt.push_str(RedactionClass::UrlSecret.marker());
            rebuilt.push('@');
            rebuilt.push_str(&result[at_pos + 1..]);
            result = rebuilt;
            changed += 1;
        }
    }

    // Scrub sensitive query parameter values.
    if let Some(q_pos) = result.find('?') {
        let frag_pos = result[q_pos..].find('#').map(|o| q_pos + o);
        let query_end = frag_pos.unwrap_or(result.len());
        let query = &result[q_pos + 1..query_end];
        let mut rebuilt_pairs = Vec::new();
        for pair in query.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                let lower_k = k.to_ascii_lowercase();
                if matches!(
                    lower_k.as_str(),
                    "token" | "key" | "api_key" | "apikey" | "secret" | "password" | "sig" | "code"
                ) && !v.is_empty()
                {
                    rebuilt_pairs.push(format!("{k}={}", RedactionClass::UrlSecret.marker()));
                    changed += 1;
                    continue;
                }
            }
            rebuilt_pairs.push(pair.to_owned());
        }
        let mut rebuilt = String::with_capacity(result.len());
        rebuilt.push_str(&result[..=q_pos]);
        rebuilt.push_str(&rebuilt_pairs.join("&"));
        if let Some(f) = frag_pos {
            rebuilt.push_str(&result[f..]);
        }
        result = rebuilt;
    }

    (result, changed)
}

fn scrub_tokens(input: &str, counts: &mut BTreeMap<RedactionClass, usize>) -> String {
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    let bytes = input.as_bytes();
    while i < bytes.len() {
        // Keep existing `[redacted:...]` markers untouched.
        if input[i..].starts_with("[redacted:")
            && let Some(end) = input[i..].find(']')
        {
            out.push_str(&input[i..=i + end]);
            i += end + 1;
            continue;
        }
        if is_token_byte(bytes[i]) {
            let start = i;
            while i < bytes.len() && is_token_byte(bytes[i]) {
                i += 1;
            }
            let tok = &input[start..i];
            if let Some(class) = classify_secret_token(tok) {
                out.push_str(class.marker());
                *counts.entry(class).or_insert(0) += 1;
            } else if let Some((lhs, rhs)) = tok.split_once('=')
                && !rhs.is_empty()
                && let Some(class) = classify_secret_token(rhs)
            {
                out.push_str(lhs);
                out.push('=');
                out.push_str(class.marker());
                *counts.entry(class).or_insert(0) += 1;
            } else {
                out.push_str(tok);
            }
        } else {
            let ch = input[i..].chars().next().expect("valid utf8 boundary");
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn is_token_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'+' | b'/' | b'=')
}

fn classify_secret_token(token: &str) -> Option<RedactionClass> {
    if token.starts_with("mhns_") && token.len() >= 10 {
        return Some(RedactionClass::RoxToken);
    }
    if [
        "sk-ant-",
        "sk-",
        "ghp_",
        "gho_",
        "github_pat_",
        "xoxb-",
        "xoxp-",
        "AKIA",
        "ASIA",
    ]
    .iter()
    .any(|prefix| token.starts_with(prefix) && token.len() >= prefix.len() + 8)
    {
        return Some(RedactionClass::ProviderKey);
    }
    if is_jwt(token) {
        return Some(RedactionClass::Jwt);
    }
    if token.len() >= 32
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=' | b'_' | b'-'))
        && shannon_entropy(token) > 4.0
    {
        return Some(RedactionClass::HighEntropy);
    }
    None
}

fn is_jwt(token: &str) -> bool {
    let mut parts = token.split('.');
    let (Some(header), Some(payload), Some(sig), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    if header.len() < 8 || payload.len() < 8 || sig.len() < 16 {
        return false;
    }
    use base64::Engine as _;
    let Ok(decoded) = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(header) else {
        return false;
    };
    decoded.starts_with(b"{") && serde_json::from_slice::<serde_json::Value>(&decoded).is_ok()
}

fn shannon_entropy(text: &str) -> f64 {
    let len = text.len();
    if len == 0 {
        return 0.0;
    }
    let mut freq = [0u32; 256];
    for b in text.bytes() {
        freq[usize::from(b)] += 1;
    }
    let len_f = len as f64;
    let mut entropy = 0.0;
    for count in freq {
        if count > 0 {
            let p = f64::from(count) / len_f;
            entropy -= p * p.log2();
        }
    }
    entropy
}

// ---------------------------------------------------------------------------
// ACL-scoped sessions.search (D02)
// ---------------------------------------------------------------------------

/// Metadata of one session returned by the core ACL reader.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewableSessionRecord {
    /// Session id.
    pub session_id: Uuid,
    /// Owning project if any.
    pub project_id: Option<Uuid>,
    /// Owning team if any.
    pub team_id: Option<TeamId>,
    /// Session title.
    pub title: String,
    /// Raw journal frames (projected before searching).
    pub frames: Vec<RawJournalFrame>,
}

/// Port implemented by the session repository returning ONLY sessions the caller has
/// `ViewAccessLevel` for via `entity_access`.
#[async_trait]
pub trait SessionJournalReaderPort: Send + Sync {
    /// Load raw frames of one session if `actor` has `ViewAccessLevel` on it; `None` if forbidden/missing.
    async fn load_session(
        &self,
        actor: &Actor,
        session_id: Uuid,
    ) -> Result<Option<ViewableSessionRecord>, ErrorCode>;

    /// List all sessions `actor` can view via `entity_access` (never returns foreign sessions).
    async fn list_viewable_sessions(
        &self,
        actor: &Actor,
    ) -> Result<Vec<ViewableSessionRecord>, ErrorCode>;
}

/// Request for `sessions.search`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionSearchRequest {
    /// Search query string (1..=200 chars).
    pub query: String,
    /// Maximum hits to return (default 20, max 100).
    #[serde(default)]
    pub limit: Option<usize>,
    /// Whether to include autocomplete suggestions derived strictly from authorized hits.
    #[serde(default)]
    pub include_suggestions: bool,
}

/// One matching session hit from `sessions.search`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSearchHit {
    /// Matching session id.
    pub session_id: Uuid,
    /// Scrubbed session title.
    pub title: String,
    /// Turn number of the matching projected entry.
    pub turn: u32,
    /// Redacted snippet (max 240 chars).
    pub snippet: String,
}

/// Response for `sessions.search`. Counts and suggestions reflect ONLY ACL+grant-authorized sessions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSearchResponse {
    /// Authorized hits.
    pub hits: Vec<SessionSearchHit>,
    /// Total authorized matches (never counts unauthorized/out-of-scope sessions).
    pub total: usize,
    /// Autocomplete suggestions derived strictly from authorized sessions (never leaks foreign titles/terms).
    pub suggestions: Vec<String>,
}

/// Service implementing `sessions.journal` and ACL-scoped `sessions.search`.
pub struct SessionJournalService {
    broker: Arc<Broker>,
    reader: Arc<dyn SessionJournalReaderPort>,
}

impl SessionJournalService {
    /// Compose the journal & search service.
    #[must_use]
    pub fn new(broker: Arc<Broker>, reader: Arc<dyn SessionJournalReaderPort>) -> Self {
        Self { broker, reader }
    }

    /// `sessions.journal`: returns strictly allowlisted, scrubbed entries for one session.
    ///
    /// # Errors
    ///
    /// Refuses with closed [`ErrorCode`] on missing grant, revocation, or missing ACL.
    pub async fn journal(
        &self,
        actor: &Actor,
        package: &PackageId,
        session_id: Uuid,
    ) -> Result<Vec<ProjectedEntry>, ErrorCode> {
        let Some(record) = self.reader.load_session(actor, session_id).await? else {
            return Err(ErrorCode::NotFound);
        };
        let target = Target::Entity {
            object: ObjectKind::AgentSession,
            id: session_id.to_string(),
            project: record.project_id,
            team: record.team_id,
        };
        let decision = self
            .broker
            .decide(actor, package, Capability::SessionsRead, &target)
            .await
            .map_err(|_| ErrorCode::HostUnavailable)?;
        match decision {
            Decision::Allow(_) => Ok(project_journal(package, &record.frames)),
            Decision::Deny(denial) => Err(map_deny(denial.code)),
        }
    }

    /// `sessions.search`: searches ONLY projected entries of sessions that pass BOTH caller ACL
    /// (`entity_access`) AND the package's `sessions.read` grant scope. Suggestions are derived
    /// solely from that authorized subset so zero cross-scope leakage can occur.
    ///
    /// # Errors
    ///
    /// Returns [`ErrorCode::InvalidInput`] for empty or oversized queries.
    pub async fn search(
        &self,
        actor: &Actor,
        package: &PackageId,
        request: SessionSearchRequest,
    ) -> Result<SessionSearchResponse, ErrorCode> {
        let needle = request.query.trim().to_ascii_lowercase();
        if needle.is_empty() || needle.len() > 200 {
            return Err(ErrorCode::InvalidInput);
        }
        let limit = request.limit.unwrap_or(20).clamp(1, 100);

        let viewable = self.reader.list_viewable_sessions(actor).await?;
        let mut hits = Vec::new();
        let mut suggestion_terms = BTreeSet::new();

        for session in viewable {
            let target = Target::Entity {
                object: ObjectKind::AgentSession,
                id: session.session_id.to_string(),
                project: session.project_id,
                team: session.team_id,
            };
            let decision = self
                .broker
                .decide(actor, package, Capability::SessionsRead, &target)
                .await
                .map_err(|_| ErrorCode::HostUnavailable)?;
            if !matches!(decision, Decision::Allow(_)) {
                // Out of grant scope: completely invisible to results, totals, and suggestions.
                continue;
            }

            let (clean_title, _) = scrub_secrets(&session.title);
            if request.include_suggestions {
                collect_prefix_suggestions(&clean_title, &needle, &mut suggestion_terms);
            }

            let projected = project_journal(package, &session.frames);
            for entry in projected {
                if let Some(text) = &entry.text {
                    if request.include_suggestions {
                        collect_prefix_suggestions(text, &needle, &mut suggestion_terms);
                    }
                    if text.to_ascii_lowercase().contains(&needle)
                        || clean_title.to_ascii_lowercase().contains(&needle)
                    {
                        hits.push(SessionSearchHit {
                            session_id: session.session_id,
                            title: clean_title.clone(),
                            turn: entry.turn,
                            snippet: excerpt(text, 240),
                        });
                    }
                }
            }
        }

        let total = hits.len();
        hits.truncate(limit);
        let suggestions: Vec<String> = suggestion_terms.into_iter().take(10).collect();

        Ok(SessionSearchResponse {
            hits,
            total,
            suggestions,
        })
    }
}

fn collect_prefix_suggestions(text: &str, needle: &str, out: &mut BTreeSet<String>) {
    for word in text.split(|c: char| !c.is_alphanumeric() && c != '-' && c != '_') {
        let lower = word.to_ascii_lowercase();
        if lower.len() >= 3 && lower.starts_with(needle) {
            out.insert(lower);
        }
    }
}

fn excerpt(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        text.to_owned()
    } else {
        let cut: String = text.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{cut}…")
    }
}

fn map_deny(code: crate::domain::authority::decide::DenyCode) -> ErrorCode {
    use crate::domain::authority::decide::DenyCode;
    match code {
        DenyCode::NotInstalled => ErrorCode::NotInstalled,
        DenyCode::Deactivated => ErrorCode::Deactivated,
        DenyCode::CapabilityUnavailable => ErrorCode::CapabilityUnavailable,
        DenyCode::PolicyDenied => ErrorCode::PolicyDenied,
        DenyCode::PermissionDenied => ErrorCode::PermissionDenied,
        DenyCode::PermissionRevoked => ErrorCode::PermissionRevoked,
        DenyCode::Forbidden => ErrorCode::Forbidden,
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::domain::authority::capability::Scope;
    use crate::domain::authority::testing::*;

    struct FakeJournalReader {
        /// Map of `(user_id, session_id)` -> record (simulates `entity_access` ACL).
        acl: Vec<(String, ViewableSessionRecord)>,
    }

    #[async_trait]
    impl SessionJournalReaderPort for FakeJournalReader {
        async fn load_session(
            &self,
            actor: &Actor,
            session_id: Uuid,
        ) -> Result<Option<ViewableSessionRecord>, ErrorCode> {
            let actor_id = actor.user.to_string();
            Ok(self
                .acl
                .iter()
                .find(|(user, rec)| user == &actor_id && rec.session_id == session_id)
                .map(|(_, rec)| rec.clone()))
        }

        async fn list_viewable_sessions(
            &self,
            actor: &Actor,
        ) -> Result<Vec<ViewableSessionRecord>, ErrorCode> {
            let actor_id = actor.user.to_string();
            Ok(self
                .acl
                .iter()
                .filter(|(user, _)| user == &actor_id)
                .map(|(_, rec)| rec.clone())
                .collect())
        }
    }

    fn base_frame(kind: ProjectedEntryKind, text: Option<&str>) -> RawJournalFrame {
        RawJournalFrame {
            entry_id: Uuid::now_v7(),
            at: start(),
            turn: 1,
            kind,
            tool_call_id: None,
            parent_tool_call_id: None,
            tool_name: None,
            tool_kind: None,
            status: None,
            text: text.map(str::to_owned),
            plan_entries: Vec::new(),
            attachments: Vec::new(),
            has_raw_input: false,
            has_raw_output: false,
            has_vendor_meta: false,
            has_approval_args: false,
            has_env_or_headers: false,
        }
    }

    #[test]
    fn projection_scrubs_all_planted_secret_classes_and_strips_other_package_results() {
        let jwt = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c";
        let pem = concat!(
            "-----BEGIN ",
            "RSA PRIVATE KEY-----\nMIIEowIBAAKCAQEA1234567890\n-----END ",
            "RSA PRIVATE KEY-----"
        );
        let aws_key = concat!("AKIA", "IOSFODNN7EXAMPLE");
        let high_ent = "aB3dE5fG7hI9jK1lM2nO4pQ6rS8tU0vW2xY4zA6bC8dE";
        let planted = [
            "mySecretBearerTok99",
            "mhns_998877665544332211",
            "sk-ant-api03-1234567890abcdef",
            "ghp_1234567890abcdef1234567890",
            aws_key,
            jwt,
            "MIIEowIBAAKCAQEA1234567890",
            "dbpass99",
            "qsSecret42",
            high_ent,
        ];

        let prompt_text = format!(
            "Authorization: Bearer mySecretBearerTok99 rox=mhns_998877665544332211 \
             ant=sk-ant-api03-1234567890abcdef gh=ghp_1234567890abcdef1234567890 \
             aws={aws_key} jwt={jwt} \
             url=https://admin:dbpass99@db.example.com/x?token=qsSecret42 \
             blob={high_ent}\n{pem}"
        );

        let mut own_tool = base_frame(
            ProjectedEntryKind::ToolResult,
            Some("own result with Bearer mySecretBearerTok99"),
        );
        own_tool.tool_name = Some(format!(
            "ext__{}__fetch",
            package().as_str().replace(['.', '-'], "_")
        ));

        let mut foreign_tool = base_frame(
            ProjectedEntryKind::ToolResult,
            Some("foreign package secret output MUST NOT APPEAR"),
        );
        foreign_tool.tool_name = Some("ext__other_pkg__dump".to_owned());
        foreign_tool.has_raw_output = true;
        foreign_tool.has_vendor_meta = true;

        let mut raw_call = base_frame(ProjectedEntryKind::ToolCall, Some("raw tool args"));
        raw_call.tool_name = Some("bash".to_owned());
        raw_call.has_raw_input = true;
        raw_call.has_env_or_headers = true;

        let frames = vec![
            base_frame(ProjectedEntryKind::UserPrompt, Some(&prompt_text)),
            own_tool,
            foreign_tool,
            raw_call,
        ];
        let projected = project_journal(&package(), &frames);
        let serialized = serde_json::to_string(&projected).unwrap();

        for secret in planted {
            assert!(
                !serialized.contains(secret),
                "planted secret `{secret}` leaked in projection: {serialized}"
            );
        }
        assert!(!serialized.contains("MUST NOT APPEAR"));
        assert!(!serialized.contains("raw tool args"));
        assert!(projected[1].text.as_deref().unwrap().contains("own result"));
        assert!(projected[2].text.is_none());
        assert!(projected[3].text.is_none());
    }

    #[tokio::test]
    async fn d02_sessions_search_enforces_acl_and_grant_scope_with_zero_leak_in_suggestions() {
        let s_allowed = Uuid::from_u128(0x101);
        let s_out_of_grant = Uuid::from_u128(0x102);
        let s_foreign_acl = Uuid::from_u128(0x103);

        let world = base_world();
        let clock = Arc::new(FakeClock::new());
        world.with(|state| {
            state.available.insert(Capability::SessionsRead);
            // Grant covers ONLY s_allowed, not s_out_of_grant or s_foreign_acl.
            state.grants.push(standing_grant(
                Capability::SessionsRead,
                Scope::Entities {
                    object: ObjectKind::AgentSession,
                    ids: BTreeSet::from([s_allowed.to_string()]),
                },
            ));
        });

        let reader = Arc::new(FakeJournalReader {
            acl: vec![
                (
                    ann().to_string(),
                    ViewableSessionRecord {
                        session_id: s_allowed,
                        project_id: None,
                        team_id: None,
                        title: "Q4 Zephyr Roadmap".to_owned(),
                        frames: vec![base_frame(
                            ProjectedEntryKind::AgentMessage,
                            Some("zephyr-alpha milestone ready"),
                        )],
                    },
                ),
                (
                    ann().to_string(),
                    ViewableSessionRecord {
                        session_id: s_out_of_grant,
                        project_id: None,
                        team_id: None,
                        title: "Zephyr-Secret-Unscoped".to_owned(),
                        frames: vec![base_frame(
                            ProjectedEntryKind::AgentMessage,
                            Some("zephyr-unscoped private discussion"),
                        )],
                    },
                ),
                (
                    "user_bob".to_owned(),
                    ViewableSessionRecord {
                        session_id: s_foreign_acl,
                        project_id: None,
                        team_id: None,
                        title: "Zephyr-Bobs-Confidential".to_owned(),
                        frames: vec![base_frame(
                            ProjectedEntryKind::AgentMessage,
                            Some("zephyr-bob-secret acquisition plan"),
                        )],
                    },
                ),
            ],
        });

        let svc = SessionJournalService::new(Arc::new(broker(&world, &clock)), reader);
        let res = svc
            .search(
                &ann_person(),
                &package(),
                SessionSearchRequest {
                    query: "zephyr".to_owned(),
                    limit: Some(20),
                    include_suggestions: true,
                },
            )
            .await
            .expect("search succeeds");

        // Only s_allowed appears; total is 1 (not 3).
        assert_eq!(res.total, 1);
        assert_eq!(res.hits.len(), 1);
        assert_eq!(res.hits[0].session_id, s_allowed);

        // Suggestions contain ONLY terms from s_allowed; zero cross-scope/cross-ACL leakage!
        assert!(res.suggestions.contains(&"zephyr-alpha".to_owned()));
        assert!(!res.suggestions.iter().any(|s| s.contains("unscoped")));
        assert!(!res.suggestions.iter().any(|s| s.contains("bob")));
        assert!(!res.suggestions.iter().any(|s| s.contains("confidential")));
    }
}

//! Scheduled & background routine sponsorship consent domain contracts.
//!
//! Paid background work requires explicit confirmation by the responsible
//! user in their own session. Consent is bound to:
//! - an immutable terms version (`terms_version`, `terms_digest`) covering the
//!   job, its actions, its trigger conditions, its validity term, and its
//!   spending ceiling,
//! - the responsible payer (`payer_user_id`, optional `payer_account_id`), and
//! - the active `membership_generation` (and `team_id` when in a team).
//!
//! Version and scope checks run both before queue start and before each new
//! paid send. Legacy schedules without consent and schedules whose confirmed
//! scope changes automatically pause paid runs and expose a structured pause
//! reason.

use std::collections::BTreeMap;

use anyhow::Result;
use chrono::{DateTime, Utc};
use futures::future::BoxFuture;
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;
use routine_program::{RoutineProgram, Step};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use utoipa::ToSchema;

use crate::code_check::without_sdk;
use crate::event_trigger::{ActionTrigger, RoutineTrigger};
use crate::models::{ActionPolicyError, ResolvedTaskTarget, ScheduledAction};

pub mod binding;
#[cfg(test)]
mod test;

pub use binding::{
    BindingClaims, BindingError, BindingSigner, SponsoredRun, SponsoredRuns,
    SponsorshipBindingToken,
};

/// Why paid runs for a schedule are currently paused or blocked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SponsorshipPauseReason {
    /// Legacy or newly created schedule has not yet been confirmed for paid runs.
    MissingConsent,
    /// Actions, trigger conditions, or owner scope changed after confirmation.
    ScopeChanged,
    /// The responsible user explicitly revoked sponsorship consent.
    ConsentRevoked,
    /// The confirmed sponsorship validity term elapsed.
    ConsentExpired,
    /// Payer's team membership generation changed since consent was confirmed.
    MembershipChanged,
    /// Payer account is closed, suspended, or otherwise ineligible to sponsor.
    PayerUnavailable,
    /// Confirmed spending ceiling has been reached.
    CeilingReached,
}

impl SponsorshipPauseReason {
    /// Stable machine code matching SQL check constraints and wire payloads.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::MissingConsent => "missing_consent",
            Self::ScopeChanged => "scope_changed",
            Self::ConsentRevoked => "consent_revoked",
            Self::ConsentExpired => "consent_expired",
            Self::MembershipChanged => "membership_changed",
            Self::PayerUnavailable => "payer_unavailable",
            Self::CeilingReached => "ceiling_reached",
        }
    }

    /// Parse a persisted pause reason string.
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "missing_consent" => Some(Self::MissingConsent),
            "scope_changed" => Some(Self::ScopeChanged),
            "consent_revoked" => Some(Self::ConsentRevoked),
            "consent_expired" => Some(Self::ConsentExpired),
            "membership_changed" => Some(Self::MembershipChanged),
            "payer_unavailable" => Some(Self::PayerUnavailable),
            "ceiling_reached" => Some(Self::CeilingReached),
            _ => None,
        }
    }

    /// Human-readable explanation shown in the owner UI and error responses.
    #[must_use]
    pub fn message(self) -> &'static str {
        match self {
            Self::MissingConsent => {
                "Paid runs are paused until the responsible user confirms sponsorship consent."
            }
            Self::ScopeChanged => {
                "Paid runs were paused because the schedule's actions or trigger conditions changed."
            }
            Self::ConsentRevoked => {
                "Paid runs are paused because payment sponsorship consent was revoked."
            }
            Self::ConsentExpired => {
                "Paid runs are paused because the confirmed sponsorship term has ended."
            }
            Self::MembershipChanged => {
                "Paid runs are paused because team membership changed; re-confirm under your current membership."
            }
            Self::PayerUnavailable => {
                "Paid runs are paused because the responsible payer account is unavailable."
            }
            Self::CeilingReached => {
                "Paid runs are paused because the sponsorship spending ceiling was reached."
            }
        }
    }
}

/// Lifecycle state of a schedule's sponsorship consent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SponsorshipStatus {
    /// Schedule has no paid steps that require sponsorship consent.
    NotRequired,
    /// Schedule requires sponsorship consent and has none yet.
    Unconfirmed,
    /// Active consent confirmed for the current terms version and membership.
    Confirmed,
    /// Paid runs were paused automatically due to a scope, membership, or expiry check.
    Paused,
    /// Consent was explicitly revoked by the responsible user.
    Revoked,
    /// Prior consent was replaced by a newer immutable terms version.
    Superseded,
}

impl SponsorshipStatus {
    /// Stable wire/database status string.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotRequired => "not_required",
            Self::Unconfirmed => "unconfirmed",
            Self::Confirmed => "confirmed",
            Self::Paused => "paused",
            Self::Revoked => "revoked",
            Self::Superseded => "superseded",
        }
    }

    /// Parse a persisted DB consent status.
    #[must_use]
    pub fn from_db(status: &str) -> Option<Self> {
        match status {
            "confirmed" => Some(Self::Confirmed),
            "paused" => Some(Self::Paused),
            "revoked" => Some(Self::Revoked),
            "superseded" => Some(Self::Superseded),
            _ => None,
        }
    }
}

/// Summary of one configured action step inside a sponsored job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SponsorshipActionSummary {
    pub kind: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    pub paid: bool,
}

/// Summary of schedule/event trigger conditions shown at consent review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SponsorshipTriggerSummary {
    pub kind: String,
    pub description: String,
    pub has_conditions: bool,
}

/// Validity interval of a confirmed sponsorship agreement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SponsorshipTerm {
    pub starts_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ends_at: Option<DateTime<Utc>>,
}

/// Verified immutable sponsorship grant attached to a run and shared with U5 / U7Harness.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SponsorshipGrant {
    #[schema(value_type = String, format = Uuid)]
    pub job_id: Uuid,
    pub terms_version: i64,
    pub scope_digest: String,
    pub terms_digest: String,
    pub configuration_revision: i64,
    #[schema(value_type = String)]
    pub payer_user_id: RoxUserIdStr<'static>,
    #[schema(value_type = Option<String>, format = Uuid)]
    pub payer_account_id: Option<Uuid>,
    pub membership_generation: i64,
    #[schema(value_type = Option<String>, format = Uuid)]
    pub team_id: Option<Uuid>,
    pub ceiling_micro_usd: i64,
    pub term: SponsorshipTerm,
}

impl SponsorshipGrant {
    /// Alias matching OmniRoute U5/U6 `consentVersion` naming.
    #[must_use]
    pub fn consent_version(&self) -> i64 {
        self.terms_version
    }
}

/// Complete view returned to the responsible user in their own session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SponsorshipView {
    #[schema(value_type = String, format = Uuid)]
    pub job_id: Uuid,
    pub job_name: String,
    pub configuration_revision: i64,
    pub requires_paid_sponsorship: bool,
    pub enabled: bool,
    pub status: SponsorshipStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terms_version: Option<i64>,
    pub scope_digest: String,
    pub terms_digest: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirmed_terms_digest: Option<String>,
    pub payer_user_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<String>, format = Uuid)]
    pub payer_account_id: Option<Uuid>,
    pub membership_generation: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirmed_membership_generation: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<String>, format = Uuid)]
    pub team_id: Option<Uuid>,
    pub actions: Vec<SponsorshipActionSummary>,
    pub trigger_conditions: SponsorshipTriggerSummary,
    pub term: SponsorshipTerm,
    pub ceiling_micro_usd: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirmed_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revoked_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pause_reason: Option<SponsorshipPauseReason>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pause_reason_message: Option<String>,
}

/// Request payload from the responsible user confirming payment sponsorship.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmSponsorshipRequest {
    /// Maximum spend authorized under these terms in micro-USD (must be > 0).
    pub ceiling_micro_usd: i64,
    /// Optional expiration timestamp; must be in the future if present.
    #[serde(default)]
    pub ends_at: Option<DateTime<Utc>>,
}

/// Optional reason metadata when revoking sponsorship consent.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RevokeSponsorshipRequest {
    #[serde(default)]
    pub reason: Option<String>,
}

/// Structured refusal returned when queue start or a paid send lacks valid sponsorship.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{}", .reason.message())]
pub struct SponsorshipDenied {
    pub reason: SponsorshipPauseReason,
}

impl From<SponsorshipPauseReason> for SponsorshipDenied {
    fn from(reason: SponsorshipPauseReason) -> Self {
        Self { reason }
    }
}

/// Current payer & membership state resolved for U5 verification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PayerContext {
    pub payer_user_id: RoxUserIdStr<'static>,
    pub payer_account_id: Option<Uuid>,
    pub membership_generation: i64,
    pub team_id: Option<Uuid>,
    pub payer_eligible: bool,
    /// Actual spend for the current terms version, read from its ledger row.
    pub spent_micro_usd: i64,
    /// Outstanding hold reservations for the current terms version.
    pub held_micro_usd: i64,
}

impl PayerContext {
    /// Minimal eligible personal payer context when account/team linkage is absent.
    #[must_use]
    pub fn personal(payer_user_id: RoxUserIdStr<'static>) -> Self {
        Self {
            payer_user_id,
            payer_account_id: None,
            membership_generation: 0,
            team_id: None,
            payer_eligible: true,
            spent_micro_usd: 0,
            held_micro_usd: 0,
        }
    }
}

/// Lifecycle state of a per-invocation sponsorship hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SponsorshipHoldState {
    Held,
    Settled,
    Released,
    Forfeited,
}

impl SponsorshipHoldState {
    /// Stable database/wire string for the hold state.
    #[must_use]
    pub fn as_db(self) -> &'static str {
        match self {
            Self::Held => "held",
            Self::Settled => "settled",
            Self::Released => "released",
            Self::Forfeited => "forfeited",
        }
    }

    /// Parse a persisted hold state.
    #[must_use]
    pub fn from_db(state: &str) -> Option<Self> {
        match state {
            "held" => Some(Self::Held),
            "settled" => Some(Self::Settled),
            "released" => Some(Self::Released),
            "forfeited" => Some(Self::Forfeited),
            _ => None,
        }
    }
}

/// Input to atomically reserve a sponsorship hold before a paid send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SponsorshipHoldRequest {
    pub action_id: Uuid,
    pub terms_version: i64,
    pub invocation_id: Uuid,
    pub amount_micro_usd: i64,
    pub expires_at: DateTime<Utc>,
}

/// A persisted per-invocation sponsorship hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SponsorshipHold {
    pub id: Uuid,
    pub action_id: Uuid,
    pub terms_version: i64,
    pub invocation_id: Uuid,
    pub amount_micro_usd: i64,
    pub state: SponsorshipHoldState,
    pub expires_at: DateTime<Utc>,
}

/// Result of attempting to reserve a sponsorship hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SponsorshipReserveOutcome {
    Reserved(SponsorshipHold),
    Existing(SponsorshipHold),
    CeilingReached,
}

/// Persisted immutable terms joined with their consent status row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SponsorshipRecord {
    pub action_id: Uuid,
    pub terms_version: i64,
    pub configuration_revision: i64,
    pub scope_digest: String,
    pub terms_digest: String,
    pub job_name: String,
    pub actions_snapshot: Vec<SponsorshipActionSummary>,
    pub trigger_snapshot: SponsorshipTriggerSummary,
    pub payer_user_id: String,
    pub payer_account_id: Option<Uuid>,
    pub membership_generation: i64,
    pub team_id: Option<Uuid>,
    pub term: SponsorshipTerm,
    pub ceiling_micro_usd: i64,
    pub status: SponsorshipStatus,
    pub pause_reason: Option<SponsorshipPauseReason>,
    pub confirmed_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
}

/// Input to mint an immutable terms version + confirm consent atomically.
#[derive(Debug, Clone)]
pub struct NewSponsorshipConsent {
    pub action_id: Uuid,
    pub configuration_revision: i64,
    pub scope_digest: String,
    pub terms_digest: String,
    pub job_name: String,
    pub actions_snapshot: Vec<SponsorshipActionSummary>,
    pub trigger_snapshot: SponsorshipTriggerSummary,
    pub payer_user_id: String,
    pub payer_account_id: Option<Uuid>,
    pub membership_generation: i64,
    pub team_id: Option<Uuid>,
    pub term: SponsorshipTerm,
    pub ceiling_micro_usd: i64,
    pub confirmed_by_user_id: String,
}

/// Default sponsorship spend ceiling when presenting an unconfirmed schedule ($5.00).
pub const DEFAULT_SUGGESTED_CEILING_MICRO_USD: i64 = 5_000_000;

/// Whether a TypeScript routine code step can initiate paid AI or spawned sub-routine work.
///
/// The check is token-based and conservative: it follows destructuring,
/// renamed parameters and short aliases such as `const { ai } = macro` or
/// `const m = macro; m.ai.decide(...)`. A computed property on `macro` or an
/// uncertain destructuring counts as paid.
#[must_use]
pub fn code_uses_ai(source: &str) -> bool {
    let tokens = JsToken::lex(source);
    let mut macro_aliases = vec!["macro".to_owned()];
    loop {
        let before = macro_aliases.len();
        for i in 0..tokens.len() {
            if let (
                Some(JsToken::Ident(alias)),
                Some(JsToken::Punct('=')),
                Some(JsToken::Ident(rhs)),
            ) = (tokens.get(i), tokens.get(i + 1), tokens.get(i + 2))
                && macro_aliases.contains(rhs)
                && !is_property_name(&tokens, i)
                && !macro_aliases.contains(alias)
            {
                macro_aliases.push(alias.clone());
            }
            if let Some(
                [
                    JsToken::Ident(prop),
                    JsToken::Punct(':'),
                    JsToken::Ident(alias),
                ],
            ) = tokens.get(i..i + 3)
                && prop == "macro"
                && !macro_aliases.contains(alias)
            {
                macro_aliases.push(alias.clone());
            }
        }
        if macro_aliases.len() == before {
            break;
        }
    }

    let mut routine_aliases = vec!["routines".to_owned()];
    loop {
        let before = routine_aliases.len();
        for i in 0..tokens.len() {
            if tokens.get(i) != Some(&JsToken::Punct('='))
                || !is_assignment(&tokens, i)
                || is_property_name(&tokens, i.saturating_sub(1))
            {
                continue;
            }
            let Some(JsToken::Ident(alias)) = i.checked_sub(1).and_then(|j| tokens.get(j)) else {
                continue;
            };
            let Some(JsToken::Ident(rhs)) = tokens.get(i + 1) else {
                continue;
            };
            if macro_aliases.contains(rhs)
                && let Some((property, _)) = property_access(&tokens, i + 2)
                && property == "routines"
                && !routine_aliases.contains(alias)
            {
                routine_aliases.push(alias.clone());
            }
        }
        if routine_aliases.len() == before {
            break;
        }
    }

    for i in 0..tokens.len() {
        match &tokens[i] {
            JsToken::Ident(name) if name == "subRoutines" => return true,
            JsToken::Ident(name) if macro_aliases.contains(name) => {
                let Some((property, next)) = property_access(&tokens, i + 1) else {
                    continue;
                };
                if property == "ai" || property == "subRoutines" || property == UNKNOWN_PROPERTY {
                    return true;
                }
                if property == "routines"
                    && let Some((method, _)) = property_access(&tokens, next)
                    && (method == "create" || method == UNKNOWN_PROPERTY)
                {
                    return true;
                }
            }
            JsToken::Ident(name) if routine_aliases.contains(name) => {
                if let Some((method, _)) = property_access(&tokens, i + 1)
                    && (method == "create" || method == UNKNOWN_PROPERTY)
                {
                    return true;
                }
            }
            JsToken::Str(value) if value == "subRoutines" => return true,
            JsToken::Punct('=')
                if is_assignment(&tokens, i)
                    && i > 0
                    && tokens.get(i - 1) == Some(&JsToken::Punct('}')) =>
            {
                let Some(open) = matching_open_brace(&tokens, i - 1) else {
                    continue;
                };
                let entries = object_pattern_entries(&tokens, open, i - 1);
                let Some(JsToken::Ident(rhs)) = tokens.get(i + 1) else {
                    continue;
                };
                if !macro_aliases.contains(rhs) {
                    continue;
                }
                if let Some((property, _)) = property_access(&tokens, i + 2) {
                    if property == "ai" || property == "subRoutines" || property == UNKNOWN_PROPERTY
                    {
                        return true;
                    }
                    if property != "routines" {
                        continue;
                    }
                    for entry in &entries {
                        let Some((key, _, _)) = object_entry_shape(entry) else {
                            return true;
                        };
                        if matches!(key.as_deref(), Some("create") | None) {
                            return true;
                        }
                    }
                    continue;
                }
                for entry in &entries {
                    let Some((key, alias, nested)) = object_entry_shape(entry) else {
                        return true;
                    };
                    match key.as_deref() {
                        Some("ai" | "subRoutines") => return true,
                        Some("routines") if nested => return true,
                        Some("routines") => {
                            if let Some(alias) = alias
                                && !routine_aliases.contains(&alias)
                            {
                                routine_aliases.push(alias);
                            }
                        }
                        Some(_) => {}
                        None => return true,
                    }
                }
            }
            _ => {}
        }
    }
    false
}

const UNKNOWN_PROPERTY: &str = "\u{0}unknown";

#[derive(Debug, Clone, PartialEq, Eq)]
enum JsToken {
    Ident(String),
    Str(String),
    Punct(char),
    Other,
}

impl JsToken {
    fn lex(source: &str) -> Vec<Self> {
        let chars: Vec<char> = source.chars().collect();
        let mut tokens = Vec::new();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c.is_whitespace() {
                i += 1;
            } else if c == '/' && chars.get(i + 1) == Some(&'/') {
                i += 2;
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            } else if c == '/' && chars.get(i + 1) == Some(&'*') {
                i += 2;
                while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                    i += 1;
                }
                i = (i + 2).min(chars.len());
            } else if c == '"' || c == '\'' || c == '`' {
                let quote = c;
                i += 1;
                let mut value = String::new();
                while i < chars.len() {
                    let ch = chars[i];
                    if ch == '\\' {
                        i += 2;
                        continue;
                    }
                    if ch == quote {
                        i += 1;
                        break;
                    }
                    if quote == '`' && ch == '$' && chars.get(i + 1) == Some(&'{') {
                        let start = i + 2;
                        let mut depth = 1i32;
                        let mut j = start;
                        while j < chars.len() {
                            match chars[j] {
                                '{' => depth += 1,
                                '}' => {
                                    depth -= 1;
                                    if depth == 0 {
                                        break;
                                    }
                                }
                                _ => {}
                            }
                            j += 1;
                        }
                        let inner: String = chars[start..j.min(chars.len())].iter().collect();
                        tokens.extend(Self::lex(&inner));
                        i = (j + 1).min(chars.len());
                        continue;
                    }
                    value.push(ch);
                    i += 1;
                }
                tokens.push(Self::Str(value));
            } else if c.is_ascii_alphabetic() || c == '_' || c == '$' {
                let start = i;
                i += 1;
                while i < chars.len()
                    && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '$')
                {
                    i += 1;
                }
                tokens.push(Self::Ident(chars[start..i].iter().collect()));
            } else if c.is_ascii_digit() {
                i += 1;
                while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '.') {
                    i += 1;
                }
                tokens.push(Self::Other);
            } else {
                tokens.push(Self::Punct(c));
                i += 1;
            }
        }
        tokens
    }
}

fn is_property_name(tokens: &[JsToken], index: usize) -> bool {
    matches!(tokens.get(index.wrapping_sub(1)), Some(JsToken::Punct('.')))
}

fn is_assignment(tokens: &[JsToken], index: usize) -> bool {
    if matches!(tokens.get(index + 1), Some(JsToken::Punct('=' | '>'))) {
        return false;
    }
    !matches!(
        tokens.get(index.wrapping_sub(1)),
        Some(JsToken::Punct('=' | '!' | '<' | '>'))
    )
}

/// Property access starting after an object expression: `.name`, `?.name`,
/// `["name"]`, or a computed `[...]` (reported as unknown).
fn property_access(tokens: &[JsToken], index: usize) -> Option<(String, usize)> {
    let mut i = index;
    if tokens.get(i) == Some(&JsToken::Punct('?')) {
        i += 1;
    }
    match tokens.get(i)? {
        JsToken::Punct('.') => match tokens.get(i + 1)? {
            JsToken::Ident(name) => Some((name.clone(), i + 2)),
            _ => None,
        },
        JsToken::Punct('[') => match tokens.get(i + 1)? {
            JsToken::Str(name) if tokens.get(i + 2) == Some(&JsToken::Punct(']')) => {
                Some((name.clone(), i + 3))
            }
            JsToken::Punct(']') => None,
            _ => {
                let mut j = i + 1;
                while let Some(token) = tokens.get(j) {
                    if token == &JsToken::Punct(']') {
                        return Some((UNKNOWN_PROPERTY.to_owned(), j + 1));
                    }
                    j += 1;
                }
                None
            }
        },
        _ => None,
    }
}

fn matching_open_brace(tokens: &[JsToken], close: usize) -> Option<usize> {
    let mut depth = 0i32;
    for i in (0..=close).rev() {
        match tokens.get(i) {
            Some(JsToken::Punct('}')) => depth += 1,
            Some(JsToken::Punct('{')) => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

fn object_pattern_entries(tokens: &[JsToken], open: usize, close: usize) -> Vec<Vec<JsToken>> {
    let mut entries = Vec::new();
    let mut start = open + 1;
    let mut depth = 0i32;
    for i in open + 1..close {
        match tokens.get(i) {
            Some(JsToken::Punct('{' | '[' | '(')) => depth += 1,
            Some(JsToken::Punct('}' | ']' | ')')) => depth -= 1,
            Some(JsToken::Punct(',')) if depth == 0 => {
                entries.push(tokens[start..i].to_vec());
                start = i + 1;
            }
            _ => {}
        }
    }
    if start < close {
        entries.push(tokens[start..close].to_vec());
    }
    entries
}

/// Returns (key, bound alias, nested pattern present). `None` means the entry
/// is not a plain identifier/string key (for example computed).
fn object_entry_shape(entry: &[JsToken]) -> Option<(Option<String>, Option<String>, bool)> {
    let key = match entry.first()? {
        JsToken::Ident(name) | JsToken::Str(name) => name.clone(),
        _ => return None,
    };
    if entry.len() == 1 {
        return Some((Some(key.clone()), Some(key), false));
    }
    if entry.get(1) != Some(&JsToken::Punct(':')) {
        return Some((Some(key), None, false));
    }
    match entry.get(2)? {
        JsToken::Ident(alias) => Some((Some(key), Some(alias.clone()), false)),
        JsToken::Punct('{') => Some((Some(key), None, true)),
        _ => None,
    }
}

/// Whether running or evaluating this schedule can incur paid AI calls.
#[must_use]
pub fn requires_paid_sponsorship(action: &ScheduledAction) -> bool {
    let (_, steps_paid) = summarize_actions(&action.task);
    steps_paid || summarize_trigger(&action.trigger).has_conditions
}

/// Summarize configured steps and determine whether the schedule incurs paid AI runs.
#[must_use]
pub fn summarize_actions(task: &Value) -> (Vec<SponsorshipActionSummary>, bool) {
    let Ok(program) = RoutineProgram::from_task(task) else {
        let paid = task
            .get("model")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.trim().is_empty())
            || task.get("bot_id").is_some()
            || task.get("agent").is_some()
            || task.get("prompt").is_some()
            || task.get("user_prompt").is_some();
        let summary = SponsorshipActionSummary {
            kind: if paid { "agent" } else { "steps" }.to_owned(),
            title: "Configured task".to_owned(),
            target: task
                .get("model")
                .and_then(Value::as_str)
                .map(str::to_owned),
            paid,
        };
        return (vec![summary], paid);
    };

    let mut actions = Vec::with_capacity(program.steps.len());
    let mut requires_paid = false;

    for step in &program.steps {
        match step {
            Step::Code(code) => {
                let uses_ai = code_uses_ai(&code.source);
                requires_paid |= uses_ai;
                actions.push(SponsorshipActionSummary {
                    kind: "code".to_owned(),
                    title: code.title.clone(),
                    target: code.id.as_ref().map(|id| id.as_str().to_owned()),
                    paid: uses_ai,
                });
            }
            Step::Agent(agent) => {
                requires_paid = true;
                let (kind, target) = match ResolvedTaskTarget::of(agent) {
                    Ok(ResolvedTaskTarget::Model { model }) => {
                        ("model".to_owned(), Some(model.to_owned()))
                    }
                    Ok(ResolvedTaskTarget::Agent { bot_id, model }) => (
                        "agent".to_owned(),
                        Some(match model {
                            Some(model) => format!("{bot_id} ({model})"),
                            None => bot_id.to_string(),
                        }),
                    ),
                    Err(_) => ("agent".to_owned(), agent.model.clone()),
                };
                let title = agent
                    .instructions
                    .lines()
                    .next()
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
                    .map(|line| line.chars().take(80).collect::<String>())
                    .filter(|line| !line.is_empty())
                    .unwrap_or_else(|| "Ask AI".to_owned());
                actions.push(SponsorshipActionSummary {
                    kind,
                    title,
                    target,
                    paid: true,
                });
            }
        }
    }

    for sub in &program.sub_routines {
        let sub_paid = sub.steps.iter().any(|step| match step {
            Step::Agent(_) => true,
            Step::Code(code) => code_uses_ai(&code.source),
        });
        requires_paid |= sub_paid;
        actions.push(SponsorshipActionSummary {
            kind: "sub_routine".to_owned(),
            title: sub.name.clone(),
            target: Some(sub.id.as_str().to_owned()),
            paid: sub_paid,
        });
    }

    (actions, requires_paid)
}

/// Inspect trigger conditions for UI disclosure and immutable scope hashing.
#[must_use]
pub fn summarize_trigger(trigger: &ActionTrigger) -> SponsorshipTriggerSummary {
    match trigger {
        ActionTrigger::Cron { schedule, timezone } => SponsorshipTriggerSummary {
            kind: "cron".to_owned(),
            description: format!("Schedule ({}) in {}", schedule.as_str(), timezone),
            has_conditions: false,
        },
        ActionTrigger::Events { filters } => {
            let names: Vec<_> = filters
                .as_slice()
                .iter()
                .flat_map(|f| f.events().iter().map(|e| e.as_str()))
                .collect();
            let has_conditions = filters.has_conditions();
            SponsorshipTriggerSummary {
                kind: "events".to_owned(),
                description: format!("On events: {}", names.join(", ")),
                has_conditions,
            }
        }
        ActionTrigger::Once { at } => SponsorshipTriggerSummary {
            kind: "once".to_owned(),
            description: format!("Once at {}", at.to_rfc3339()),
            has_conditions: false,
        },
        ActionTrigger::Multiple { triggers } => {
            let mut schedules = 0usize;
            let mut event_rules = 0usize;
            let mut has_conditions = false;
            for trigger in triggers.as_slice() {
                match trigger {
                    RoutineTrigger::Cron { .. } | RoutineTrigger::Once { .. } => {
                        schedules += 1;
                    }
                    RoutineTrigger::Events { filters } => {
                        event_rules += 1;
                        has_conditions = has_conditions || filters.has_conditions();
                    }
                }
            }
            let parts = match (schedules > 0, event_rules > 0) {
                (true, true) => format!(
                    "Schedule + {event_rules} event rule(s)"
                ),
                (true, false) => "Multiple schedule triggers".to_owned(),
                (false, true) => format!("{event_rules} event rule(s)"),
                (false, false) => "Multiple triggers".to_owned(),
            };
            SponsorshipTriggerSummary {
                kind: "multiple".to_owned(),
                description: parts,
                has_conditions,
            }
        }
    }
}

fn canonicalize_json(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut sorted = BTreeMap::new();
            for (k, v) in map {
                sorted.insert(k.clone(), canonicalize_json(v));
            }
            let out: serde_json::Map<String, Value> = sorted.into_iter().collect();
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(canonicalize_json).collect()),
        other => other.clone(),
    }
}

/// Canonical SHA-256 hex digest over job identity, owner, configured actions,
/// and trigger conditions. Intentionally excludes mutable scheduler bookkeeping
/// (`enabled`, `claimed`, `next_run_at`, `updated_at`) and the SDK the code was
/// last checked against (`task.sdk`): an SDK release rewrites that field when
/// the code checks unchanged, and the owner's consent must survive it.
#[must_use]
pub fn compute_scope_digest(action: &ScheduledAction) -> String {
    scope_digest_over(action, &without_sdk(&action.task))
}

/// The digest consents confirmed before `task.sdk` was left out carry. Such a
/// consent holds until the next SDK release changes `task.sdk`; its terms rows
/// are immutable, so it can't be re-stamped. Remove once no confirmed consent
/// predates the change.
fn legacy_scope_digest(action: &ScheduledAction) -> String {
    scope_digest_over(action, &action.task)
}

fn scope_digest_over(action: &ScheduledAction, task: &Value) -> String {
    let trigger_json = serde_json::to_value(&action.trigger).unwrap_or(Value::Null);
    let payload = json!({
        "job_id": action.id,
        "owner": action.owner.principal_id(),
        "task": canonicalize_json(task),
        "trigger": canonicalize_json(&trigger_json),
    });
    let encoded = serde_json::to_vec(&payload).unwrap_or_default();
    hex::encode(Sha256::digest(encoded))
}

/// Whether a consent confirmed with `scope_digest` covers `action` as it is now.
fn consent_covers(scope_digest: &str, action: &ScheduledAction) -> bool {
    scope_digest == compute_scope_digest(action) || scope_digest == legacy_scope_digest(action)
}

/// Canonical SHA-256 hex digest binding scope, payer, membership generation,
/// term, and spending ceiling into an immutable terms version fingerprint.
#[must_use]
pub fn compute_terms_digest(
    scope_digest: &str,
    payer_user_id: &str,
    payer_account_id: Option<Uuid>,
    membership_generation: i64,
    team_id: Option<Uuid>,
    term: SponsorshipTerm,
    ceiling_micro_usd: i64,
) -> String {
    let payload = json!({
        "scope_digest": scope_digest,
        "payer_user_id": payer_user_id,
        "payer_account_id": payer_account_id,
        "membership_generation": membership_generation,
        "team_id": team_id,
        "term_starts_at": term.starts_at.to_rfc3339(),
        "term_ends_at": term.ends_at.map(|d| d.to_rfc3339()),
        "ceiling_micro_usd": ceiling_micro_usd,
    });
    let encoded = serde_json::to_vec(&payload).unwrap_or_default();
    hex::encode(Sha256::digest(encoded))
}

/// Pure U5 / sponsorship verification evaluating an action against its
/// latest persisted consent record and live payer membership generation.
pub fn evaluate_sponsorship(
    action: &ScheduledAction,
    latest: Option<&SponsorshipRecord>,
    payer: &PayerContext,
    now: DateTime<Utc>,
) -> std::result::Result<Option<SponsorshipGrant>, SponsorshipPauseReason> {
    if !requires_paid_sponsorship(action) {
        return Ok(None);
    }

    if let Some(record) = latest
        && (record.status == SponsorshipStatus::Revoked || record.revoked_at.is_some())
    {
        return Err(SponsorshipPauseReason::ConsentRevoked);
    }
    if !payer.payer_eligible {
        return Err(SponsorshipPauseReason::PayerUnavailable);
    }

    let Some(record) = latest else {
        return Err(SponsorshipPauseReason::MissingConsent);
    };
    if !consent_covers(&record.scope_digest, action) {
        return Err(SponsorshipPauseReason::ScopeChanged);
    }
    if record.status == SponsorshipStatus::Paused {
        return Err(record
            .pause_reason
            .unwrap_or(SponsorshipPauseReason::MissingConsent));
    }
    if record.status == SponsorshipStatus::Superseded {
        return Err(record
            .pause_reason
            .unwrap_or(SponsorshipPauseReason::ScopeChanged));
    }
    if record.payer_user_id != payer.payer_user_id.as_ref()
        || record.payer_account_id != payer.payer_account_id
    {
        return Err(SponsorshipPauseReason::PayerUnavailable);
    }
    if record.membership_generation != payer.membership_generation || record.team_id != payer.team_id
    {
        return Err(SponsorshipPauseReason::MembershipChanged);
    }
    if record.term.ends_at.is_some_and(|ends| now >= ends) {
        return Err(SponsorshipPauseReason::ConsentExpired);
    }
    if record.ceiling_micro_usd <= 0
        || i128::from(payer.spent_micro_usd) + i128::from(payer.held_micro_usd)
            >= i128::from(record.ceiling_micro_usd)
    {
        return Err(SponsorshipPauseReason::CeilingReached);
    }

    let expected_terms_digest = compute_terms_digest(
        &record.scope_digest,
        &record.payer_user_id,
        record.payer_account_id,
        record.membership_generation,
        record.team_id,
        record.term,
        record.ceiling_micro_usd,
    );
    if record.terms_digest != expected_terms_digest {
        return Err(SponsorshipPauseReason::ScopeChanged);
    }

    let job_id = action.id.ok_or(SponsorshipPauseReason::ScopeChanged)?;
    if record.action_id != job_id {
        return Err(SponsorshipPauseReason::ScopeChanged);
    }

    Ok(Some(SponsorshipGrant {
        job_id,
        terms_version: record.terms_version,
        scope_digest: record.scope_digest.clone(),
        terms_digest: record.terms_digest.clone(),
        configuration_revision: record.configuration_revision,
        payer_user_id: payer.payer_user_id.clone(),
        payer_account_id: record.payer_account_id,
        membership_generation: record.membership_generation,
        team_id: record.team_id,
        ceiling_micro_usd: record.ceiling_micro_usd,
        term: record.term,
    }))
}

/// Build the owner-visible `SponsorshipView` from the current action, latest
/// consent record (if any), and live payer/membership state.
#[must_use]
pub fn build_sponsorship_view(
    action: &ScheduledAction,
    latest: Option<&SponsorshipRecord>,
    payer: &PayerContext,
    now: DateTime<Utc>,
) -> SponsorshipView {
    let job_id = action.id.unwrap_or_else(Uuid::nil);
    let (actions, steps_paid) = summarize_actions(&action.task);
    let trigger_conditions = summarize_trigger(&action.trigger);
    let requires_paid = steps_paid || trigger_conditions.has_conditions;
    let scope_digest = compute_scope_digest(action);

    if !requires_paid {
        let term = SponsorshipTerm {
            starts_at: action.created_at,
            ends_at: None,
        };
        let terms_digest = compute_terms_digest(
            &scope_digest,
            payer.payer_user_id.as_ref(),
            payer.payer_account_id,
            payer.membership_generation,
            payer.team_id,
            term,
            0,
        );
        return SponsorshipView {
            job_id,
            job_name: action.name.clone(),
            configuration_revision: action.configuration_revision.get(),
            requires_paid_sponsorship: false,
            enabled: action.enabled,
            status: SponsorshipStatus::NotRequired,
            terms_version: latest.map(|r| r.terms_version),
            scope_digest,
            terms_digest,
            confirmed_terms_digest: latest.map(|r| r.terms_digest.clone()),
            payer_user_id: payer.payer_user_id.to_string(),
            payer_account_id: payer.payer_account_id,
            membership_generation: payer.membership_generation,
            confirmed_membership_generation: latest.map(|r| r.membership_generation),
            team_id: payer.team_id,
            actions,
            trigger_conditions,
            term,
            ceiling_micro_usd: latest.map_or(0, |r| r.ceiling_micro_usd),
            confirmed_at: latest.map(|r| r.confirmed_at),
            revoked_at: latest.and_then(|r| r.revoked_at),
            pause_reason: None,
            pause_reason_message: None,
        };
    }

    let eval = evaluate_sponsorship(action, latest, payer, now);
    let (status, pause_reason) = match eval {
        Ok(Some(_)) => (SponsorshipStatus::Confirmed, None),
        Ok(None) => (SponsorshipStatus::NotRequired, None),
        Err(reason) => {
            let status = match latest {
                None => SponsorshipStatus::Unconfirmed,
                Some(r) if r.status == SponsorshipStatus::Revoked => SponsorshipStatus::Revoked,
                Some(r)
                    if r.status == SponsorshipStatus::Confirmed
                        || r.status == SponsorshipStatus::Paused
                        || r.status == SponsorshipStatus::Superseded =>
                {
                    SponsorshipStatus::Paused
                }
                Some(_) => SponsorshipStatus::Paused,
            };
            (status, Some(reason))
        }
    };

    let (term, ceiling_micro_usd, terms_version, confirmed_terms_digest, confirmed_at, revoked_at) =
        match latest {
            Some(record) => (
                record.term,
                record.ceiling_micro_usd,
                Some(record.terms_version),
                Some(record.terms_digest.clone()),
                Some(record.confirmed_at),
                record.revoked_at,
            ),
            None => (
                SponsorshipTerm {
                    starts_at: now,
                    ends_at: None,
                },
                DEFAULT_SUGGESTED_CEILING_MICRO_USD,
                None,
                None,
                None,
                None,
            ),
        };

    let current_terms_digest = compute_terms_digest(
        &scope_digest,
                payer.payer_user_id.as_ref(),
                payer.payer_account_id,
                payer.membership_generation,
                payer.team_id,
                term,
                ceiling_micro_usd,
    );

    SponsorshipView {
        job_id,
        job_name: action.name.clone(),
        configuration_revision: action.configuration_revision.get(),
        requires_paid_sponsorship: true,
        enabled: action.enabled && status == SponsorshipStatus::Confirmed,
        status,
        terms_version,
        scope_digest,
        terms_digest: current_terms_digest,
        confirmed_terms_digest,
        payer_user_id: payer.payer_user_id.to_string(),
        payer_account_id: payer.payer_account_id,
        membership_generation: payer.membership_generation,
        confirmed_membership_generation: latest.map(|r| r.membership_generation),
        team_id: payer.team_id,
        actions,
        trigger_conditions,
        term,
        ceiling_micro_usd,
        confirmed_at,
        revoked_at,
        pause_reason,
        pause_reason_message: pause_reason.map(|r| r.message().to_owned()),
    }
}

/// Port enforcing scheduled sponsorship consent before queue start, before
/// each paid send, and when viewing/confirming/revoking consent.
pub trait ScheduledSponsorshipGate: Send + Sync + 'static {
    /// Whether sponsorship enforcement is active (false only for unit-test default).
    fn is_enforced(&self) -> bool {
        true
    }

    /// Re-check version, payer, membership generation, and scope before queue start.
    /// Pauses paid runs on failure.
    fn authorize_queue_start<'a>(
        &'a self,
        action: &'a ScheduledAction,
    ) -> BoxFuture<'a, Result<Option<SponsorshipGrant>>>;

    /// Re-check queued event run by `action_id` before claim/queue start.
    /// Loads latest persisted configuration and consent state.
    fn authorize_queued_action_id(
        &self,
        action_id: Uuid,
    ) -> BoxFuture<'_, Result<Option<SponsorshipGrant>>>;

    /// Re-check immutable terms version, current persisted scope, payer, and
    /// membership generation before each new paid send. Pauses paid runs on failure.
    fn authorize_paid_send<'a>(
        &'a self,
        action: &'a ScheduledAction,
        queued_grant: Option<&'a SponsorshipGrant>,
    ) -> BoxFuture<'a, Result<Option<SponsorshipGrant>>>;

    /// View current sponsorship terms, bindings, and pause reason for an action.
    fn view_sponsorship<'a>(
        &'a self,
        action: &'a ScheduledAction,
    ) -> BoxFuture<'a, Result<SponsorshipView>>;

    /// Confirm sponsorship in the responsible user's own session, minting a new
    /// immutable terms version bound to scope, payer, and membership generation.
    fn confirm_sponsorship<'a>(
        &'a self,
        action: &'a ScheduledAction,
        confirmed_by: &'a RoxUserIdStr<'static>,
        request: ConfirmSponsorshipRequest,
    ) -> BoxFuture<'a, Result<SponsorshipView>>;

    /// Revoke active sponsorship consent and pause paid runs immediately.
    fn revoke_sponsorship<'a>(
        &'a self,
        action: &'a ScheduledAction,
        revoked_by: &'a RoxUserIdStr<'static>,
        request: RevokeSponsorshipRequest,
    ) -> BoxFuture<'a, Result<SponsorshipView>>;

    /// Pause paid runs when confirmed scope (actions or triggers) changes.
    fn handle_scope_change<'a>(
        &'a self,
        action: &'a ScheduledAction,
    ) -> BoxFuture<'a, Result<()>>;

    /// Atomically reserve a hold for a paid send under the grant's terms.
    fn reserve_paid_send<'a>(
        &'a self,
        _grant: &'a SponsorshipGrant,
        _request: SponsorshipHoldRequest,
    ) -> BoxFuture<'a, Result<Option<SponsorshipHold>>> {
        Box::pin(async { Ok(None) })
    }

    /// Release a hold when the paid send is proven not to have happened.
    fn release_paid_send(&self, _hold_id: Uuid, _invocation_id: Uuid) -> BoxFuture<'_, Result<()>> {
        Box::pin(async { Ok(()) })
    }

    /// Forfeit expired holds whose outcome is unknown, moving them to spend.
    fn forfeit_expired_holds(
        &self,
        _now: DateTime<Utc>,
        _limit: i64,
    ) -> BoxFuture<'_, Result<usize>> {
        Box::pin(async { Ok(0) })
    }
}

/// Default no-op sponsorship gate for source compatibility in isolated unit tests
/// that do not exercise payment sponsorship. Production composition MUST inject
/// a real [`ScheduledSponsorshipGate`].
#[derive(Debug, Clone, Copy, Default)]
pub struct DisabledSponsorshipGate;

impl ScheduledSponsorshipGate for DisabledSponsorshipGate {
    fn is_enforced(&self) -> bool {
        false
    }

    fn authorize_queue_start<'a>(
        &'a self,
        _action: &'a ScheduledAction,
    ) -> BoxFuture<'a, Result<Option<SponsorshipGrant>>> {
        Box::pin(async { Ok(None) })
    }

    fn authorize_queued_action_id(
        &self,
        _action_id: Uuid,
    ) -> BoxFuture<'_, Result<Option<SponsorshipGrant>>> {
        Box::pin(async { Ok(None) })
    }

    fn authorize_paid_send<'a>(
        &'a self,
        _action: &'a ScheduledAction,
        queued_grant: Option<&'a SponsorshipGrant>,
    ) -> BoxFuture<'a, Result<Option<SponsorshipGrant>>> {
        let cloned = queued_grant.cloned();
        Box::pin(async move { Ok(cloned) })
    }

    fn view_sponsorship<'a>(
        &'a self,
        action: &'a ScheduledAction,
    ) -> BoxFuture<'a, Result<SponsorshipView>> {
        let owner = action
            .owner_user()
            .cloned()
            .unwrap_or_else(|_| RoxUserIdStr::parse_from_str("macro|unknown@rox.one").expect("valid fallback"));
        let view = build_sponsorship_view(
            action,
            None,
            &PayerContext::personal(owner),
            Utc::now(),
        );
        Box::pin(async move { Ok(view) })
    }

    fn confirm_sponsorship<'a>(
        &'a self,
        _action: &'a ScheduledAction,
        _confirmed_by: &'a RoxUserIdStr<'static>,
        _request: ConfirmSponsorshipRequest,
    ) -> BoxFuture<'a, Result<SponsorshipView>> {
        Box::pin(async { anyhow::bail!("sponsorship confirmation is not configured") })
    }

    fn revoke_sponsorship<'a>(
        &'a self,
        _action: &'a ScheduledAction,
        _revoked_by: &'a RoxUserIdStr<'static>,
        _request: RevokeSponsorshipRequest,
    ) -> BoxFuture<'a, Result<SponsorshipView>> {
        Box::pin(async { anyhow::bail!("sponsorship revocation is not configured") })
    }

    fn handle_scope_change<'a>(
        &'a self,
        _action: &'a ScheduledAction,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(async { Ok(()) })
    }
}

/// Outbound persistence contract for immutable sponsorship terms, consent state,
/// live payer membership resolution, and pausing paid runs.
pub trait SponsorshipRepository: Send + Sync + 'static {
    /// Resolve payer identity, active `owner_team_membership_history` generation,
    /// eligibility, and accrued spend in the active window.
    fn resolve_payer_context<'a>(
        &'a self,
        owner: &'a RoxUserIdStr<'static>,
        action_id: Option<Uuid>,
        since: Option<DateTime<Utc>>,
    ) -> BoxFuture<'a, Result<PayerContext>>;

    /// Load the latest sponsorship consent + joined immutable terms for `action_id`,
    /// along with the current persisted `ScheduledAction` (if any).
    fn load_latest_for_action<'a>(
        &'a self,
        action_id: Uuid,
    ) -> BoxFuture<'a, Result<(Option<ScheduledAction>, Option<SponsorshipRecord>)>>;

    /// Insert a new immutable terms row and mark it the single confirmed consent
    /// for `action_id`, superseding any prior confirmed consent in one transaction.
    fn insert_confirmed_consent<'a>(
        &'a self,
        consent: NewSponsorshipConsent,
    ) -> BoxFuture<'a, Result<SponsorshipRecord>>;

    /// Pause paid runs for `action_id` with `reason`: marks any active consent as
    /// `paused` with `pause_reason` AND disables the schedule (`enabled = false`).
    fn pause_paid_runs<'a>(
        &'a self,
        action_id: Uuid,
        reason: SponsorshipPauseReason,
    ) -> BoxFuture<'a, Result<()>>;

    /// Revoke any active/paused consent for `action_id`, setting `revoked_at`,
    /// `pause_reason = consent_revoked`, and disabling the schedule (`enabled = false`).
    fn revoke_consent<'a>(
        &'a self,
        action_id: Uuid,
        revoked_by: &'a RoxUserIdStr<'static>,
    ) -> BoxFuture<'a, Result<Option<SponsorshipRecord>>>;

    /// Atomically reserve a hold against the terms spend ledger.
    fn reserve_hold(
        &self,
        _request: SponsorshipHoldRequest,
    ) -> BoxFuture<'_, Result<SponsorshipReserveOutcome>> {
        Box::pin(async { anyhow::bail!("hold reservation is not supported") })
    }

    /// Release a held reservation when the send is proven not to have happened.
    fn release_hold(
        &self,
        _hold_id: Uuid,
        _invocation_id: Uuid,
    ) -> BoxFuture<'_, Result<()>> {
        Box::pin(async { anyhow::bail!("hold reservation is not supported") })
    }

    /// Forfeit expired holds whose outcome is unknown. Returns rows moved.
    fn forfeit_expired_holds(
        &self,
        _now: DateTime<Utc>,
        _limit: i64,
    ) -> BoxFuture<'_, Result<usize>> {
        Box::pin(async { Ok(0) })
    }
}

/// Standard repository-backed implementation of [`ScheduledSponsorshipGate`]
/// performing both queue-start and per-paid-send U5 checks.
pub struct RepositorySponsorshipGate<R> {
    repo: std::sync::Arc<R>,
}

impl<R> RepositorySponsorshipGate<R> {
    pub fn new(repo: std::sync::Arc<R>) -> Self {
        Self { repo }
    }
}

impl<R: SponsorshipRepository> RepositorySponsorshipGate<R> {
    async fn evaluate_live(
        &self,
        passed_action: &ScheduledAction,
        queued_grant: Option<&SponsorshipGrant>,
    ) -> Result<Option<SponsorshipGrant>> {
        let action_id = passed_action
            .id
            .ok_or_else(|| SponsorshipDenied::from(SponsorshipPauseReason::MissingConsent))?;
        let (persisted_action, latest) = self.repo.load_latest_for_action(action_id).await?;

        // Check both the action snapshot passed into this run AND the latest
        // persisted action row (detecting in-flight scope changes made after
        // queuing under the same job ID).
        let live_action = persisted_action.as_ref().unwrap_or(passed_action);
        let live_scope_digest = compute_scope_digest(live_action);
        if live_scope_digest != compute_scope_digest(passed_action) {
            if requires_paid_sponsorship(live_action) || requires_paid_sponsorship(passed_action) {
                // Only pause if latest consent isn't already confirmed for the modified live scope.
                if latest.as_ref().is_none_or(|r| {
                    !consent_covers(&r.scope_digest, live_action)
                        || r.status != SponsorshipStatus::Confirmed
                }) {
                    self.repo
                        .pause_paid_runs(action_id, SponsorshipPauseReason::ScopeChanged)
                        .await?;
                }
                return Err(SponsorshipDenied::from(SponsorshipPauseReason::ScopeChanged).into());
            }
            return Ok(None);
        }

        let owner = live_action.owner_user()?;
        let since = latest.as_ref().map(|r| r.term.starts_at);
        let payer = self
            .repo
            .resolve_payer_context(owner, Some(action_id), since)
            .await?;
        let now = Utc::now();

        match evaluate_sponsorship(live_action, latest.as_ref(), &payer, now) {
            Ok(Some(grant)) => {
                if let Some(prev) = queued_grant
                    && (prev.terms_version != grant.terms_version
                        || prev.scope_digest != grant.scope_digest
                        || prev.terms_digest != grant.terms_digest
                        || prev.membership_generation != grant.membership_generation)
                {
                    if prev.terms_version == grant.terms_version {
                        self.repo
                            .pause_paid_runs(action_id, SponsorshipPauseReason::ScopeChanged)
                            .await?;
                    }
                    return Err(
                        SponsorshipDenied::from(SponsorshipPauseReason::ScopeChanged).into(),
                    );
                }
                Ok(Some(grant))
            }
            Ok(None) => Ok(None),
            Err(reason) => {
                // Keep consent_revoked status if already revoked, while ensuring schedule
                // paid runs are paused.
                if reason != SponsorshipPauseReason::ConsentRevoked {
                    self.repo.pause_paid_runs(action_id, reason).await?;
                }
                Err(SponsorshipDenied::from(reason).into())
            }
        }
    }
}

impl<R: SponsorshipRepository> ScheduledSponsorshipGate for RepositorySponsorshipGate<R> {
    fn authorize_queue_start<'a>(
        &'a self,
        action: &'a ScheduledAction,
    ) -> BoxFuture<'a, Result<Option<SponsorshipGrant>>> {
        Box::pin(async move { self.evaluate_live(action, None).await })
    }

    fn authorize_queued_action_id(
        &self,
        action_id: Uuid,
    ) -> BoxFuture<'_, Result<Option<SponsorshipGrant>>> {
        Box::pin(async move {
            let (Some(action), _) = self.repo.load_latest_for_action(action_id).await? else {
                return Err(SponsorshipDenied::from(SponsorshipPauseReason::MissingConsent).into());
            };
            self.evaluate_live(&action, None).await
        })
    }

    fn authorize_paid_send<'a>(
        &'a self,
        action: &'a ScheduledAction,
        queued_grant: Option<&'a SponsorshipGrant>,
    ) -> BoxFuture<'a, Result<Option<SponsorshipGrant>>> {
        Box::pin(async move { self.evaluate_live(action, queued_grant).await })
    }

    fn view_sponsorship<'a>(
        &'a self,
        action: &'a ScheduledAction,
    ) -> BoxFuture<'a, Result<SponsorshipView>> {
        Box::pin(async move {
            let action_id = action.id.ok_or_else(|| anyhow::anyhow!("persisted action required"))?;
            let owner = action.owner_user()?;
            let (persisted, latest) = self.repo.load_latest_for_action(action_id).await?;
            let current = persisted.as_ref().unwrap_or(action);
            let payer = self
                .repo
                .resolve_payer_context(owner, Some(action_id), latest.as_ref().map(|r| r.term.starts_at))
                .await?;
            Ok(build_sponsorship_view(
                current,
                latest.as_ref(),
                &payer,
                Utc::now(),
            ))
        })
    }

    fn confirm_sponsorship<'a>(
        &'a self,
        action: &'a ScheduledAction,
        confirmed_by: &'a RoxUserIdStr<'static>,
        request: ConfirmSponsorshipRequest,
    ) -> BoxFuture<'a, Result<SponsorshipView>> {
        Box::pin(async move {
            if request.ceiling_micro_usd <= 0 {
                return Err(ActionPolicyError::InvalidSponsorshipTerms(
                    "sponsorship ceiling must be positive".to_owned(),
                )
                .into());
            }
            let now = Utc::now();
            if let Some(ends_at) = request.ends_at
                && ends_at <= now
            {
                return Err(ActionPolicyError::InvalidSponsorshipTerms(
                    "sponsorship end time must be in the future".to_owned(),
                )
                .into());
            }
            let action_id = action
                .id
                .ok_or_else(|| anyhow::anyhow!("persisted action required"))?;
            let owner = action.owner_user()?;
            if owner != confirmed_by {
                return Err(ActionPolicyError::SponsorshipSessionRequired.into());
            }
            let (persisted, _) = self.repo.load_latest_for_action(action_id).await?;
            let current = persisted.as_ref().unwrap_or(action);
            let payer = self
                .repo
                .resolve_payer_context(owner, Some(action_id), Some(now))
                .await?;
            if !payer.payer_eligible {
                return Err(ActionPolicyError::SponsorshipPaused(
                    SponsorshipPauseReason::PayerUnavailable,
                )
                .into());
            }

            let (actions_snapshot, _) = summarize_actions(&current.task);
            let trigger_snapshot = summarize_trigger(&current.trigger);
            let scope_digest = compute_scope_digest(current);
            let term = SponsorshipTerm {
                starts_at: now,
                ends_at: request.ends_at,
            };
            let terms_digest = compute_terms_digest(
                &scope_digest,
            payer.payer_user_id.as_ref(),
            payer.payer_account_id,
            payer.membership_generation,
            payer.team_id,
            term,
            request.ceiling_micro_usd,
            );
            let inserted = self
                .repo
                .insert_confirmed_consent(NewSponsorshipConsent {
                    action_id,
                    configuration_revision: current.configuration_revision.get(),
                    scope_digest,
                    terms_digest,
                    job_name: current.name.clone(),
                    actions_snapshot,
                    trigger_snapshot,
                    payer_user_id: payer.payer_user_id.to_string(),
                    payer_account_id: payer.payer_account_id,
                    membership_generation: payer.membership_generation,
                    team_id: payer.team_id,
                    term,
                    ceiling_micro_usd: request.ceiling_micro_usd,
                    confirmed_by_user_id: confirmed_by.to_string(),
                })
                .await?;

            Ok(build_sponsorship_view(
                current,
                Some(&inserted),
                &payer,
                now,
            ))
        })
    }

    fn revoke_sponsorship<'a>(
        &'a self,
        action: &'a ScheduledAction,
        revoked_by: &'a RoxUserIdStr<'static>,
        _request: RevokeSponsorshipRequest,
    ) -> BoxFuture<'a, Result<SponsorshipView>> {
        Box::pin(async move {
            let action_id = action
                .id
                .ok_or_else(|| anyhow::anyhow!("persisted action required"))?;
            let owner = action.owner_user()?;
            if owner != revoked_by {
                return Err(ActionPolicyError::SponsorshipSessionRequired.into());
            }
            let updated_record = self.repo.revoke_consent(action_id, revoked_by).await?;
            let (persisted, latest) = self.repo.load_latest_for_action(action_id).await?;
            let current = persisted.as_ref().unwrap_or(action);
            let latest = updated_record.or(latest);
            let payer = self
                .repo
                .resolve_payer_context(owner, Some(action_id), latest.as_ref().map(|r| r.term.starts_at))
                .await?;
            Ok(build_sponsorship_view(
                current,
                latest.as_ref(),
                &payer,
                Utc::now(),
            ))
        })
    }

    fn reserve_paid_send<'a>(
        &'a self,
        grant: &'a SponsorshipGrant,
        request: SponsorshipHoldRequest,
    ) -> BoxFuture<'a, Result<Option<SponsorshipHold>>> {
        Box::pin(async move {
            if request.action_id != grant.job_id {
                anyhow::bail!("sponsorship hold action does not match grant");
            }
            if request.terms_version != grant.terms_version {
                anyhow::bail!("sponsorship hold terms version does not match grant");
            }
            let (persisted_action, _) = self.repo.load_latest_for_action(grant.job_id).await?;
            let Some(action) = persisted_action else {
                anyhow::bail!("scheduled action not found for sponsorship hold");
            };
            if self.evaluate_live(&action, Some(grant)).await?.is_none() {
                return Ok(None);
            }
            match self.repo.reserve_hold(request).await? {
                SponsorshipReserveOutcome::Reserved(hold) => Ok(Some(hold)),
                SponsorshipReserveOutcome::Existing(hold) => {
                    if hold.state == SponsorshipHoldState::Held {
                        Ok(Some(hold))
                    } else {
                        anyhow::bail!(
                            "sponsorship hold conflict: {} is {}, not held",
                            hold.id,
                            hold.state.as_db()
                        )
                    }
                }
                SponsorshipReserveOutcome::CeilingReached => {
                    self.repo
                        .pause_paid_runs(grant.job_id, SponsorshipPauseReason::CeilingReached)
                        .await?;
                    Err(SponsorshipDenied::from(SponsorshipPauseReason::CeilingReached).into())
                }
            }
        })
    }

    fn release_paid_send(&self, hold_id: Uuid, invocation_id: Uuid) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move { self.repo.release_hold(hold_id, invocation_id).await })
    }

    fn forfeit_expired_holds(
        &self,
        now: DateTime<Utc>,
        limit: i64,
    ) -> BoxFuture<'_, Result<usize>> {
        Box::pin(async move { self.repo.forfeit_expired_holds(now, limit).await })
    }

    fn handle_scope_change<'a>(
        &'a self,
        action: &'a ScheduledAction,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let Some(action_id) = action.id else {
                return Ok(());
            };
            let requires_paid = requires_paid_sponsorship(action);
            let (_, latest) = self.repo.load_latest_for_action(action_id).await?;
            let Some(record) = latest else {
                // Legacy/unconfirmed schedule changed before confirmation; if paid, ensure paused.
                if requires_paid && action.enabled {
                    self.repo
                        .pause_paid_runs(action_id, SponsorshipPauseReason::MissingConsent)
                        .await?;
                }
                return Ok(());
            };
            if !consent_covers(&record.scope_digest, action) && requires_paid {
                self.repo
                    .pause_paid_runs(action_id, SponsorshipPauseReason::ScopeChanged)
                    .await?;
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod code_uses_ai_tests {
    use super::code_uses_ai;

    #[test]
    fn detects_direct_and_aliased_ai_calls() {
        assert!(code_uses_ai(
            "export async function main({ macro }) { await macro.ai.decide({}); }"
        ));
        assert!(code_uses_ai(
            "export async function main({ macro }) { const { ai } = macro; await ai.decide({}); }"
        ));
        assert!(code_uses_ai(
            "export async function main({ macro: m }) { return m.ai.decide({}); }"
        ));
        assert!(code_uses_ai(
            "export async function main({ macro }) { const m = macro; await m[\"ai\"].decide({}); }"
        ));
        assert!(code_uses_ai(
            "export async function main({ macro }) { const { ai: helper } = macro; return helper; }"
        ));
        assert!(code_uses_ai(
            "export async function main({ macro }) { const key = 'ai'; return macro[key]; }"
        ));
        assert!(code_uses_ai(
            "export async function main({ macro }) { return `value: ${await macro.ai.decide({})}`; }"
        ));
        assert!(code_uses_ai(
            "const m = macro; const { ai } = m; await ai.decide({});"
        ));
    }

    #[test]
    fn detects_spawned_routines_and_subroutines() {
        assert!(code_uses_ai(
            "export async function main({ macro }) { await macro.routines.create({}); }"
        ));
        assert!(code_uses_ai(
            "export async function main({ macro }) { const { routines } = macro; await routines.create({}); }"
        ));
        assert!(code_uses_ai(
            "export async function main({ macro }) { const { routines: r } = macro; await r.create({}); }"
        ));
        assert!(code_uses_ai(
            "export async function main({ macro }) { const { create } = macro.routines; await create({}); }"
        ));
        assert!(code_uses_ai(
            "export async function main({ subRoutines }) { await subRoutines.followup({}); }"
        ));
    }

    #[test]
    fn leaves_unpaid_code_alone() {
        assert!(!code_uses_ai(
            "export async function main({ macro }) { await macro.pages.create({}); return 1; }"
        ));
        assert!(!code_uses_ai(
            "export async function main({ macro }) { const { pages } = macro; return pages.list(); }"
        ));
        assert!(!code_uses_ai(
            "export async function main({ macro }) { const { routines } = macro; return routines.list(); }"
        ));
        assert!(!code_uses_ai("// macro.ai.decide in a comment\nreturn 1;"));
    }
}

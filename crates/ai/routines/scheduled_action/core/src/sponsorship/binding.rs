//! Sponsored scheduled runs and the signed bindings their brain calls carry.
//!
//! When a consented sponsored schedule starts an agent step, the scheduler
//! opens a server-side [`SponsoredRun`] record (schedule, terms version,
//! payer, membership generation, bot, deadline) and mints a short-lived
//! [`SponsorshipBindingToken`] for it. The token travels to the runtime only
//! ephemerally and comes back on each brain request of that wake in the
//! `x-macro-sponsorship-binding` header. The brain gateway verifies the
//! signature and expiry, loads the open run, checks the calling agent, and
//! re-checks live consent before billing the schedule's payer. While a run is
//! open for a bot, a brain call without a valid binding to it is refused
//! before the provider: the creator never pays as a fallback.
//!
//! The token proves only which open run it was minted for; the run record
//! and live consent decide who pays.

use anyhow::Result;
use bot_id::BotId;
use chrono::{DateTime, Utc};
use futures::future::BoxFuture;
use hmac::{Hmac, Mac};
use rox_uuid::Uuid;
use sha2::{Digest, Sha256};

pub use agent_runtime_protocol_core::action::SponsorshipBindingToken;

/// One open sponsored run of a scheduled action's agent step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SponsoredRun {
    /// The run's own id, signed into its binding.
    pub run_id: Uuid,
    /// The schedule whose confirmed sponsorship pays for the run.
    pub scheduled_action_id: Uuid,
    /// The agent bot the run's step targets.
    pub bot_id: BotId,
    /// The schedule's payer (a Macro user id) when the run was opened.
    pub payer: String,
    /// The immutable sponsorship terms version the run was opened under.
    pub terms_version: i64,
    /// The payer's membership generation the run was opened under.
    pub membership_generation: i64,
    /// When the run stops counting as open, at the latest its step deadline.
    pub expires_at: DateTime<Utc>,
}

/// Server-side records of open sponsored runs.
pub trait SponsoredRuns: Send + Sync + 'static {
    /// Record `run` as open.
    fn open<'a>(&'a self, run: &'a SponsoredRun) -> BoxFuture<'a, Result<()>>;

    /// Close the run; closing a closed or unknown run changes nothing.
    fn close(&self, run_id: Uuid) -> BoxFuture<'_, Result<()>>;

    /// The newest run open for `bot`: not closed and not yet expired.
    fn open_for_bot(&self, bot: BotId) -> BoxFuture<'_, Result<Option<SponsoredRun>>>;

    /// The run `run_id` while it is not closed (expired runs included; the
    /// caller checks [`SponsoredRun::expires_at`]).
    fn get(&self, run_id: Uuid) -> BoxFuture<'_, Result<Option<SponsoredRun>>>;
}

/// What a verified binding claims: the run it was minted for, its bot, and
/// when it stops being accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BindingClaims {
    pub run_id: Uuid,
    pub bot_id: BotId,
    pub exp: DateTime<Utc>,
}

/// Why a presented binding is not accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BindingError {
    /// Not a binding this server mints.
    #[error("the sponsorship binding is malformed")]
    Malformed,
    /// Its signature does not verify.
    #[error("the sponsorship binding signature does not verify")]
    BadSignature,
    /// Past its expiry.
    #[error("the sponsorship binding has expired")]
    Expired,
}

/// The binding wire format's version prefix.
const VERSION: &str = "v1";
/// Separates the claims, and the claims from the signature.
const SEPARATOR: char = '.';
/// Longer input is never a binding: `v1` + two simple UUIDs + a timestamp + a
/// SHA-256 MAC, all hex or decimal, fit well under this.
const MAX_TOKEN_BYTES: usize = 256;
/// Derives the binding key from the configured secret, so the same secret's
/// other uses never verify a binding and a binding never verifies elsewhere.
const KEY_DOMAIN: &[u8] = b"macro/scheduled-sponsorship-binding/v1\0";

type HmacSha256 = Hmac<Sha256>;

/// Mints and verifies sponsorship bindings with HMAC-SHA256 over compact
/// claims (`v1.<run>.<bot>.<exp>`), keyed by a domain-separated derivation of
/// a server secret.
#[derive(Clone)]
pub struct BindingSigner {
    key: [u8; 32],
}

impl std::fmt::Debug for BindingSigner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("BindingSigner(<redacted>)")
    }
}

impl BindingSigner {
    /// A signer keyed by `secret`. Every replica that mints or verifies
    /// bindings must be given the same secret.
    pub fn new(secret: impl AsRef<[u8]>) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(KEY_DOMAIN);
        hasher.update(secret.as_ref());
        Self {
            key: hasher.finalize().into(),
        }
    }

    /// The binding for `run`, valid until the run's `expires_at`.
    #[must_use]
    pub fn mint(&self, run: &SponsoredRun) -> SponsorshipBindingToken {
        let claims = format!(
            "{VERSION}{SEPARATOR}{}{SEPARATOR}{}{SEPARATOR}{}",
            run.run_id.simple(),
            run.bot_id.as_uuid().simple(),
            run.expires_at.timestamp(),
        );
        let signature = hex::encode(self.mac(&claims).finalize().into_bytes());
        SponsorshipBindingToken::new(format!("{claims}{SEPARATOR}{signature}"))
    }

    /// The claims of `token`, verified at the current time.
    pub fn verify(&self, token: &str) -> Result<BindingClaims, BindingError> {
        self.verify_at(token, Utc::now())
    }

    /// The claims of `token`, verified at `now`: its signature, then its
    /// expiry. Nothing in it is trusted before the signature verifies.
    pub fn verify_at(
        &self,
        token: &str,
        now: DateTime<Utc>,
    ) -> Result<BindingClaims, BindingError> {
        let token = token.trim();
        if token.is_empty() || token.len() > MAX_TOKEN_BYTES {
            return Err(BindingError::Malformed);
        }
        let (claims, signature) = token
            .rsplit_once(SEPARATOR)
            .ok_or(BindingError::Malformed)?;
        let signature = hex::decode(signature).map_err(|_| BindingError::Malformed)?;
        self.mac(claims)
            .verify_slice(&signature)
            .map_err(|_| BindingError::BadSignature)?;

        let mut parts = claims.split(SEPARATOR);
        let (Some(VERSION), Some(run_id), Some(bot_id), Some(exp), None) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            return Err(BindingError::Malformed);
        };
        let run_id = Uuid::parse_str(run_id).map_err(|_| BindingError::Malformed)?;
        let bot_id = BotId::parse_uuid_str(bot_id).map_err(|_| BindingError::Malformed)?;
        let exp = exp
            .parse::<i64>()
            .ok()
            .and_then(|seconds| DateTime::from_timestamp(seconds, 0))
            .ok_or(BindingError::Malformed)?;
        if now >= exp {
            return Err(BindingError::Expired);
        }
        Ok(BindingClaims {
            run_id,
            bot_id,
            exp,
        })
    }

    fn mac(&self, claims: &str) -> HmacSha256 {
        let mut mac =
            HmacSha256::new_from_slice(&self.key).expect("HMAC takes a key of any length");
        mac.update(claims.as_bytes());
        mac
    }
}

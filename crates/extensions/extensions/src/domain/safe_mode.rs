//! Safe mode: one record per user that switches off every package for that user, in the web host and on the
//! server, until a person turns it off.
//!
//! The record lives in Postgres, so it survives a restart. Readers gate on it in four places that both runtimes
//! pass through: `EffectiveInstalls::effective_install`, the `/effective` handler, `Broker::evaluate_install` and
//! `Broker::is_current`, and `LeaseService::open`. Package flags are untouched: leaving safe mode brings back
//! exactly the packages that ran before.
//!
//! Entering narrows rights, so anyone may enter, an agent included. Leaving widens them again, so only a person
//! in a signed-in session may leave; a program gets `confirmation_required`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::models::{ActorKind, PortError, UserId};

/// Most suspect package ids one record keeps.
pub const MAX_SUSPECTS: usize = 8;

/// Longest device id a record keeps.
pub const MAX_DEVICE_ID: usize = 128;

/// Why safe mode is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = ExtensionSafeModeReason)]
pub enum SafeModeReason {
    /// The person turned it on in settings.
    Manual,
    /// The app started with `--safe-mode` or `ROX_SAFE_MODE=1`.
    Launch,
    /// Three loads in a row were cut while a package chunk loaded or activated.
    CrashLoop,
    /// An agent turned it on.
    Agent,
}

impl SafeModeReason {
    /// Stored text.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Launch => "launch",
            Self::CrashLoop => "crash_loop",
            Self::Agent => "agent",
        }
    }

    /// Parse stored text.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "manual" => Some(Self::Manual),
            "launch" => Some(Self::Launch),
            "crash_loop" => Some(Self::CrashLoop),
            "agent" => Some(Self::Agent),
            _ => None,
        }
    }
}

/// One `extension_safe_mode` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeModeRecord {
    /// The user it applies to.
    pub user_id: UserId,
    /// Why it is on.
    pub reason: SafeModeReason,
    /// Device that reported a launch flag or a crash loop.
    pub device_id: Option<String>,
    /// Package ids whose load was cut, for `crash_loop`.
    pub suspects: Vec<String>,
    /// Person or program that entered.
    pub entered_by: ActorKind,
    /// When it started.
    pub entered_at: DateTime<Utc>,
}

/// A request to enter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnterSafeMode {
    /// Requested reason. A program always records `agent`.
    pub reason: SafeModeReason,
    /// Reporting device.
    pub device_id: Option<String>,
    /// Suspect package ids.
    pub suspects: Vec<String>,
}

/// Why leaving was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitRefusal {
    /// A program asked; a person has to confirm in the app.
    ConfirmationRequired,
}

/// The record to store for `request` by an actor of `kind`, or `None` when the active record stays as it is.
///
/// A program always records `agent`. A second entry keeps the first reason and start time, so the banner keeps
/// naming the first cause, and adds new suspects.
#[must_use]
pub fn entered(
    user: &UserId,
    kind: ActorKind,
    request: EnterSafeMode,
    active: Option<&SafeModeRecord>,
    now: DateTime<Utc>,
) -> Option<SafeModeRecord> {
    let reason = match kind {
        ActorKind::Program => SafeModeReason::Agent,
        ActorKind::Person => request.reason,
    };
    let device_id = request
        .device_id
        .filter(|id| !id.is_empty() && id.len() <= MAX_DEVICE_ID);
    let mut suspects: Vec<String> = request
        .suspects
        .into_iter()
        .filter(|id| crate::domain::models::PackageId::parse(id).is_ok())
        .collect();
    suspects.sort();
    suspects.dedup();
    suspects.truncate(MAX_SUSPECTS);

    match active {
        None => Some(SafeModeRecord {
            user_id: user.clone(),
            reason,
            device_id,
            suspects,
            entered_by: kind,
            entered_at: now,
        }),
        Some(active) => {
            let mut merged = active.suspects.clone();
            merged.extend(suspects);
            merged.sort();
            merged.dedup();
            merged.truncate(MAX_SUSPECTS);
            (merged != active.suspects).then(|| SafeModeRecord {
                suspects: merged,
                ..active.clone()
            })
        }
    }
}

/// Whether an actor of `kind` may leave safe mode.
///
/// # Errors
///
/// [`ExitRefusal::ConfirmationRequired`] for a program.
pub fn may_exit(kind: ActorKind) -> Result<(), ExitRefusal> {
    match kind {
        ActorKind::Person => Ok(()),
        ActorKind::Program => Err(ExitRefusal::ConfirmationRequired),
    }
}

/// Storage of safe mode records.
pub trait SafeModeStore: Send + Sync {
    /// The active record of `user`.
    fn active(
        &self,
        user: &UserId,
    ) -> impl Future<Output = Result<Option<SafeModeRecord>, PortError>> + Send;

    /// Insert or replace the record of `record.user_id`.
    fn put(&self, record: &SafeModeRecord) -> impl Future<Output = Result<(), PortError>> + Send;

    /// Delete the record of `user`. `true` when one existed.
    fn clear(&self, user: &UserId) -> impl Future<Output = Result<bool, PortError>> + Send;
}

/// Enter safe mode for `user`. Idempotent: a repeat keeps the first record and merges suspects.
///
/// # Errors
///
/// Storage failures.
pub async fn enter<S: SafeModeStore>(
    store: &S,
    user: &UserId,
    kind: ActorKind,
    request: EnterSafeMode,
    now: DateTime<Utc>,
) -> Result<SafeModeRecord, PortError> {
    let active = store.active(user).await?;
    if let Some(record) = entered(user, kind, request, active.as_ref(), now) {
        store.put(&record).await?;
        return Ok(record);
    }
    // `entered` answers `None` only when a record is active.
    active.ok_or_else(|| PortError::new(std::io::Error::other("safe mode record vanished")))
}

/// Leave safe mode for `user`. `Ok(false)` when it was off.
///
/// # Errors
///
/// `Err(Ok(refusal))` for a program, `Err(Err(port))` for storage failures.
pub async fn exit<S: SafeModeStore>(
    store: &S,
    user: &UserId,
    kind: ActorKind,
) -> Result<bool, Result<ExitRefusal, PortError>> {
    may_exit(kind).map_err(Ok)?;
    store.clear(user).await.map_err(Err)
}

/// Detect whether launch arguments or `ROX_SAFE_MODE` ask to start in safe mode.
#[must_use]
pub fn is_launch_safe_mode(
    args: impl IntoIterator<Item = String>,
    env_value: Option<&str>,
) -> bool {
    let env_enabled = env_value.is_some_and(|raw| {
        let trimmed = raw.trim();
        trimmed == "1" || trimmed.eq_ignore_ascii_case("true")
    });
    if env_enabled {
        return true;
    }
    args.into_iter().any(|arg| arg == "--safe-mode")
}

/// Build the suspect list remaining after removing one package id.
#[must_use]
pub fn remove_suspect(suspects: &[String], package_id: &str) -> Vec<String> {
    suspects
        .iter()
        .filter(|candidate| candidate.as_str() != package_id)
        .cloned()
        .collect()
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn launch_safe_mode_detects_flag_and_env() {
        assert!(!is_launch_safe_mode(vec!["macro".to_owned()], None));
        assert!(!is_launch_safe_mode(vec!["macro".to_owned()], Some("0")));
        assert!(is_launch_safe_mode(
            vec!["macro".to_owned(), "--safe-mode".to_owned()],
            None
        ));
        assert!(is_launch_safe_mode(vec!["macro".to_owned()], Some("1")));
        assert!(is_launch_safe_mode(vec!["macro".to_owned()], Some("TRUE")));
    }

    #[test]
    fn remove_suspect_drops_only_target_package() {
        let remaining = remove_suspect(
            &["rox.alpha".to_owned(), "rox.beta".to_owned()],
            "rox.alpha",
        );
        assert_eq!(remaining, vec!["rox.beta".to_owned()]);
    }
}

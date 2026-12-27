#![deny(missing_docs)]
//! Provider-neutral flag loading and immutable evaluation results.

#[cfg(any(test, feature = "test-utils"))]
pub mod fake;
pub mod polling;
pub mod rox_account;

/// Every flag declared in the repository's `feature-flags.json`, one const
/// each (`enable-activity-feed` is [`flags::ENABLE_ACTIVITY_FEED`]), generated at
/// build time. Reading a flag the file doesn't declare doesn't compile.
pub mod flags {
    use super::Flag;
    include!(concat!(env!("OUT_DIR"), "/flags.rs"));
}
#[cfg(test)]
mod test;

use rootcause::Report;
use rox_user_id::user_id::RoxUserIdStr;
use std::{collections::HashMap, fmt, future::Future, num::NonZeroU64, time::Duration};

/// A flag declared in the repository's `feature-flags.json`. The only values
/// are the consts in [`flags`], generated from that file at build time, so a
/// flag read through one is declared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Flag {
    key: &'static str,
    /// The file's `dev` value: what hosted dev reads instead of the source.
    dev: Option<bool>,
}

impl Flag {
    /// The flag's key, as PostHog and flagPig name it.
    pub const fn key(self) -> &'static str {
        self.key
    }

    /// The value hosted dev reads instead of the source, if the file sets one.
    pub const fn dev(self) -> Option<bool> {
        self.dev
    }
}

/// A flag's key, for keying a snapshot a fake or test builds.
impl From<Flag> for String {
    fn from(flag: Flag) -> Self {
        flag.key.to_owned()
    }
}

impl fmt::Display for Flag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.key)
    }
}

/// What a hosted-dev read answers for a flag with a `dev` value.
static DEV_ON: FlagValue = FlagValue::Boolean(true);
static DEV_OFF: FlagValue = FlagValue::Boolean(false);

#[cfg(test)]
mod test;

/// A successfully evaluated boolean flag or multivariate assignment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlagValue {
    /// Whether a boolean flag is enabled.
    Boolean(bool),
    /// The assigned variant of an enabled multivariate flag.
    Variant(String),
}

/// Stable results from one completed load for one authenticated user.
///
/// Reads take a [`Flag`], so every key read is declared; they perform no
/// evaluation or network requests. Missing keys are distinct from failed
/// loads: only a successful load produces a snapshot. A key the source didn't
/// list is missing. A snapshot [for hosted dev](Self::in_hosted_dev) answers a
/// flag's `dev` value, when it has one, instead of the source.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FlagSnapshot {
    flags: HashMap<String, FlagValue>,
    /// Whether a flag with a `dev` value reads it instead (hosted dev).
    hosted_dev: bool,
}

impl FlagSnapshot {
    /// Construct a snapshot from successfully evaluated flags, keyed as the
    /// source names them.
    pub fn new(flags: impl IntoIterator<Item = (String, FlagValue)>) -> Self {
        Self {
            flags: flags.into_iter().collect(),
            hosted_dev: false,
        }
    }

<<<<<<< HEAD
    /// Read a switch (transport, emergency stop, diagnostics, variant):
    /// whether the provider enabled it, including any assigned variant.
    /// Disabled and missing keys return `false`, so a switch stays off until
    /// the provider answers `true`.
    pub fn is_enabled(&self, key: &str) -> bool {
||||||| 969dd62ca1
    /// Whether a flag is enabled, including any assigned variant.
    /// Disabled and missing keys return `false`.
    pub fn is_enabled(&self, key: &str) -> bool {
=======
    /// This snapshot read as hosted dev (`Environment::Develop`) reads flags:
    /// a flag with a `dev` value in `feature-flags.json` reads it, whatever the
    /// source answered; a flag without one reads the source's answer.
    #[must_use]
    pub fn in_hosted_dev(mut self) -> Self {
        self.hosted_dev = true;
        self
    }

    /// How many flags the source answered.
    pub fn len(&self) -> usize {
        self.flags.len()
    }

    /// Whether the source answered no flags.
    pub fn is_empty(&self) -> bool {
        self.flags.is_empty()
    }

    /// Whether a flag is enabled, including any assigned variant.
    /// Disabled and missing keys return `false`.
    pub fn is_enabled(&self, flag: Flag) -> bool {
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
        matches!(
            self.get(flag),
            Some(FlagValue::Boolean(true) | FlagValue::Variant(_))
        )
    }

    /// Read a product capability under its read key
    /// ([`ProductKey::read_key`]): on unless the provider answered `false`.
    /// A missing key returns `true`, an explicit `false` returns `false`,
    /// and a variant counts as enabled. The legacy key is never read.
    pub fn product_enabled(&self, key: ProductKey) -> bool {
        !matches!(self.get(key.read_key()), Some(FlagValue::Boolean(false)))
    }

    /// Read a flag, preserving the distinction between disabled and missing.
    pub fn get(&self, flag: Flag) -> Option<&FlagValue> {
        match flag.dev {
            Some(true) if self.hosted_dev => Some(&DEV_ON),
            Some(false) if self.hosted_dev => Some(&DEV_OFF),
            _ => self.flags.get(flag.key),
        }
    }

    /// Read a variant; boolean and missing flags return `None`.
    pub fn variant(&self, flag: Flag) -> Option<&str> {
        match self.get(flag) {
            Some(FlagValue::Variant(variant)) => Some(variant),
            _ => None,
        }
    }
}

/// Capability for loading all flags for an authenticated Rox user.
///
/// Implementations use the exact Rox user ID as the distinct ID, without
/// deriving it from email or normalizing it. Failures, including incomplete
/// evaluations, return an error; callers own fallback policy. No reads on the
/// resulting snapshot can trigger further evaluation.
pub trait FeatureFlags: Send + Sync {
    /// Await evaluation once, then use synchronous reads on the returned snapshot.
    fn load(
        &self,
        user_id: &RoxUserIdStr<'_>,
    ) -> impl Future<Output = Result<FlagSnapshot, Report>> + Send;
}

/// The suffix that turns a product capability's legacy key into its read key.
pub const PRODUCT_KEY_SUFFIX: &str = "-v2";

/// A product capability's flag key: on unless the provider answers `false`.
///
/// It carries two names. The legacy key is the one older builds read; its
/// remote definitions may still target a cohort, so a product read never
/// consults it. The read key is the legacy key plus [`PRODUCT_KEY_SUFFIX`].
/// A provider that does not define the read key answers nothing for it, so
/// the capability is on; an operator stops it by defining the read key with
/// `false`. Build one only with [`product_key!`](crate::product_key), which
/// derives the read key at compile time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProductKey {
    legacy: &'static str,
    read: &'static str,
}

impl ProductKey {
    /// Use [`product_key!`](crate::product_key). Fails to compile in a const
    /// unless `read` is `legacy` plus [`PRODUCT_KEY_SUFFIX`].
    #[doc(hidden)]
    pub const fn from_parts(legacy: &'static str, read: &'static str) -> Self {
        assert!(
            is_read_key_of(legacy, read),
            "a product read key is its legacy key plus PRODUCT_KEY_SUFFIX"
        );
        Self { legacy, read }
    }

    /// The key older builds read. Product reads never consult it.
    pub const fn legacy_key(self) -> &'static str {
        self.legacy
    }

    /// The key product reads consult: the legacy key plus `-v2`.
    pub const fn read_key(self) -> &'static str {
        self.read
    }
}

/// A product key converts to the key it reads, for building snapshots.
impl From<ProductKey> for String {
    fn from(key: ProductKey) -> Self {
        key.read.to_owned()
    }
}

const fn is_read_key_of(legacy: &str, read: &str) -> bool {
    let (legacy, read, suffix) = (
        legacy.as_bytes(),
        read.as_bytes(),
        PRODUCT_KEY_SUFFIX.as_bytes(),
    );
    if read.len() != legacy.len() + suffix.len() {
        return false;
    }
    let mut index = 0;
    while index < read.len() {
        let expected = if index < legacy.len() {
            legacy[index]
        } else {
            suffix[index - legacy.len()]
        };
        if read[index] != expected {
            return false;
        }
        index += 1;
    }
    true
}

/// Declare a product capability's key from its legacy key:
/// `product_key!("enable-example")` reads `enable-example-v2`.
#[macro_export]
macro_rules! product_key {
    ($legacy:literal) => {
        $crate::ProductKey::from_parts($legacy, concat!($legacy, "-v2"))
    };
}

/// Resolve a product capability from a finished load.
///
/// An explicit provider answer for the read key wins. A failed load reads on
/// and is logged with the key, so an unreachable provider cannot hide a
/// product surface. Switches do not use this: they read
/// [`FlagSnapshot::is_enabled`] and choose their own failed-load behavior.
pub fn product_enabled_or_fallback(load: Result<FlagSnapshot, Report>, key: ProductKey) -> bool {
    match load {
        Ok(snapshot) => snapshot.product_enabled(key),
        Err(error) => {
            tracing::warn!(
                ?error,
                flag = key.read_key(),
                "feature flags unavailable; the product capability stays on"
            );
            true
        }
    }
}

/// Load `user`'s flags and read a product capability.
///
/// The value is the provider's explicit answer for the read key, else on.
/// "No answer" covers a composition without a provider (`None`), a failed
/// load and a missing key. A rollout is never authorization: callers keep
/// every identity, membership, grant and billing check they had.
pub async fn product_enabled_for<Flags: FeatureFlags>(
    flags: Option<&Flags>,
    user: &RoxUserIdStr<'_>,
    key: ProductKey,
) -> bool {
    match flags {
        Some(flags) => product_enabled_or_fallback(flags.load(user).await, key),
        None => true,
    }
}

/// Explicit service evaluation identity, independent of authenticated users.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ServiceContext(&'static str);
impl ServiceContext {
    /// Select a documented, stable service distinct ID for global rollout.
    pub const fn new(distinct_id: &'static str) -> Self {
        Self(distinct_id)
    }
    /// The exact service distinct ID sent to the evaluator.
    pub const fn distinct_id(self) -> &'static str {
        self.0
    }
}

/// Load a global service decision through the same strict snapshot contract.
pub trait ServiceFeatureFlags: Send + Sync {
    /// Evaluate the explicit service context without fabricating a user identity.
    fn load_service(
        &self,
        context: ServiceContext,
    ) -> impl Future<Output = Result<FlagSnapshot, Report>> + Send;
}

/// How often polled flags are re-read: one interval for every poller and
/// cache, or each one's own. Unset everywhere but local stacks, which re-read
/// every few seconds so a flag change shows without a restart.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FlagRefresh(Option<Duration>);

impl FlagRefresh {
    /// Every reader re-reads after `secs` seconds.
    pub const fn every(secs: NonZeroU64) -> Self {
        Self(Some(Duration::from_secs(secs.get())))
    }

    /// The interval a reader whose own is `default` uses.
    pub fn or(self, default: Duration) -> Duration {
        self.0.unwrap_or(default)
    }
}

//! Versions and half-open ranges `min <= v < below`. A range string such as
//! `^0.1.0` is rejected everywhere: a version is one exact value.

use lazy_regex::regex_captures;
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use specta::Type;
use std::borrow::Cow;
use std::fmt;
use std::str::FromStr;

/// The SDK version this build implements. A new host feature is an additive
/// bump inside 0.2, so every release pinned `below 0.3.0` stays compatible;
/// the feature itself is announced in [`HOST_FEATURES`].
pub const SDK_VERSION: &str = "0.2.4";

/// The newest manifest format this build reads, versioned apart from the SDK.
/// A manifest without `compatibility.manifestFormat` is format 1, the format
/// of `manifestVersion` 0.1 and 0.2.
pub const MANIFEST_FORMAT: u32 = 1;

/// The host features this build provides. A release names the ones it needs
/// in `compatibility.requires`; any other name refuses it.
pub const HOST_FEATURES: &[&str] = &[
    DOCUMENT_PROVIDER_FEATURE,
    TASK_RUNS_FEATURE,
    DOCUMENT_CREATE_FEATURE,
];

/// The host feature of the `documentProvider` contribution kind. A manifest
/// that declares one names it in `compatibility.requires`, so an older host
/// refuses the release from the signed index instead of failing to decode it.
pub const DOCUMENT_PROVIDER_FEATURE: &str = "documentProvider";

/// The host feature of `Host.tasks`: a `backgroundTask` started on demand,
/// with progress and cancel, that outlives the view that started it.
pub const TASK_RUNS_FEATURE: &str = "taskRuns";

/// The host feature of `Host.documents`: new documents of the file types the
/// package's `documentProvider` declares with `create`.
pub const DOCUMENT_CREATE_FEATURE: &str = "documentCreate";

/// An exact semantic version, such as `0.1.0` or `1.2.3-beta.1`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Type)]
pub struct SemVer(#[specta(type = String)] semver::Version);

impl SemVer {
    const PATTERN: &'static str =
        r"^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-[0-9A-Za-z.-]+)?$";

    /// The version, or what shape it should have.
    pub fn parse(value: &str) -> Result<Self, String> {
        // semver::Version accepts build metadata; the manifest does not.
        if value.contains('+') {
            return Err(SHOULD_BE_SEMVER.to_owned());
        }
        semver::Version::parse(value)
            .map(Self)
            .map_err(|_| SHOULD_BE_SEMVER.to_owned())
    }

    /// The parsed version.
    pub fn get(&self) -> &semver::Version {
        &self.0
    }

    /// The version of this build's SDK.
    pub fn sdk() -> Self {
        Self::parse(SDK_VERSION).expect("SDK_VERSION is a version")
    }
}

const SHOULD_BE_SEMVER: &str = "should be an exact version such as 0.1.0, never a range";

/// The Rox release number: the repository `VERSION` file without the leading
/// `v`, four numeric parts compared as a tuple, such as `2026.4.28.0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Type)]
pub struct RoxVersion(#[specta(type = String)] [u32; 4]);

impl RoxVersion {
    const PATTERN: &'static str = r"^[0-9]{1,9}\.[0-9]{1,9}\.[0-9]{1,9}\.[0-9]{1,9}$";

    /// The version, or what shape it should have.
    pub fn parse(value: &str) -> Result<Self, String> {
        let Some((_, a, b, c, d)) = regex_captures!(
            r"^([0-9]{1,9})\.([0-9]{1,9})\.([0-9]{1,9})\.([0-9]{1,9})$",
            value
        ) else {
            return Err("should be a Rox version of four numbers such as 2026.4.28.0".to_owned());
        };
        let part = |text: &str| u32::from_str(text).expect("at most 9 digits fit u32");
        Ok(Self([part(a), part(b), part(c), part(d)]))
    }

    /// The four parts.
    pub fn parts(&self) -> [u32; 4] {
        self.0
    }
}

impl fmt::Display for SemVer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl fmt::Display for RoxVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c, d] = self.0;
        write!(f, "{a}.{b}.{c}.{d}")
    }
}

macro_rules! string_form {
    ($name:ident, $what:literal) => {
        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(self)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let value = String::deserialize(deserializer)?;
                Self::parse(&value).map_err(serde::de::Error::custom)
            }
        }

        impl JsonSchema for $name {
            fn schema_name() -> Cow<'static, str> {
                stringify!($name).into()
            }

            fn json_schema(_: &mut SchemaGenerator) -> Schema {
                json_schema!({
                    "type": "string",
                    "pattern": Self::PATTERN,
                    "description": $what,
                })
            }
        }
    };
}

string_form!(
    SemVer,
    "An exact semantic version such as 0.1.0. Never a range."
);
string_form!(
    RoxVersion,
    "A Rox version of four numbers, the repository VERSION file without the leading v."
);

macro_rules! range {
    ($(#[$doc:meta])* $name:ident, $version:ty) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            /// The lowest version inside the range.
            pub min: $version,
            /// The first version above the range.
            pub below: $version,
        }

        impl $name {
            /// True when no version fits: `min >= below`.
            pub fn is_empty(&self) -> bool {
                self.min >= self.below
            }

            /// True when `min <= version < below`.
            pub fn contains(&self, version: &$version) -> bool {
                &self.min <= version && version < &self.below
            }
        }
    };
}

range!(
    /// A half-open range of semantic versions: `min <= v < below`.
    SemVerRange,
    SemVer
);

range!(
    /// A half-open range of Rox versions: `min <= v < below`.
    RoxRange,
    RoxVersion
);

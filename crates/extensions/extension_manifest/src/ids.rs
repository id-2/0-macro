//! Checked strings of the manifest. Each type decodes only from a string that
//! matches its pattern, and the JSON Schema carries the same pattern. A failed
//! check names the expected shape, never the value, since it reaches logs.

use lazy_regex::regex_is_match;
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use specta::Type;
use std::borrow::Cow;
use std::fmt;

macro_rules! checked_string {
    ($(#[$doc:meta])* $name:ident, $pattern:literal, $what:literal) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Type)]
        pub struct $name(String);

        impl $name {
            /// The pattern a value matches, as in the JSON Schema.
            pub const PATTERN: &'static str = $pattern;

            /// The value, or what shape it should have.
            pub fn parse(value: &str) -> Result<Self, String> {
                if regex_is_match!($pattern, value) {
                    Ok(Self(value.to_owned()))
                } else {
                    Err(format!("should be {}", $what))
                }
            }

            /// The checked text.
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(&self.0)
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
                    "pattern": $pattern,
                    "description": $what,
                })
            }
        }
    };
}

checked_string!(
    /// `<publisher>.<name>` or `<publisher>.<group>.<name>`, for example `rox.team-tasks` or `rox.ext.linear`. Permanent.
    PackageId,
    r"^[a-z][a-z0-9-]{0,30}[a-z0-9](\.[a-z][a-z0-9-]{0,30}[a-z0-9]){1,2}$",
    "a package id <publisher>.<name> or <publisher>.<group>.<name> in lower case, such as rox.team-tasks or rox.ext.linear"
);

checked_string!(
    /// The publisher part of a package id.
    PublisherId,
    r"^[a-z][a-z0-9-]{0,30}[a-z0-9]$",
    "a publisher id of 2 to 32 lower-case letters, digits and hyphens"
);

checked_string!(
    /// A package-local id of a contribution, part, setting or tool.
    LocalId,
    r"^[a-z][a-z0-9-]{0,46}[a-z0-9]$",
    "an id of 2 to 48 lower-case letters, digits and hyphens"
);

checked_string!(
    /// The name of one entry of the module's `handlers` record. Never a path,
    /// a URL or an entry table key.
    HandlerName,
    r"^[a-z][A-Za-z0-9]{0,63}$",
    "a handler name in lowerCamelCase"
);

checked_string!(
    /// A document file type as Rox stores it: the lower-case extension
    /// without the leading dot, such as `html`, `css.map` or `c++`.
    DocumentFileType,
    r"^[a-z0-9][a-z0-9+._-]{0,31}$",
    "a file type of 1 to 32 lower-case letters, digits and + . _ -, such as html"
);

checked_string!(
    /// A host feature a release needs, such as `documentProvider`. A host
    /// refuses a release that names a feature it does not provide.
    HostFeature,
    r"^[a-z][A-Za-z0-9]{0,63}$",
    "a host feature name in lowerCamelCase, such as documentProvider"
);

checked_string!(
    /// A message name in the package namespace. It has no dot.
    MessageKey,
    r"^[a-z][A-Za-z0-9_-]{0,95}$",
    "a message name without a dot, such as card_name"
);

checked_string!(
    /// The package's i18n namespace, `ext<PascalCase>`.
    Namespace,
    r"^ext[A-Z][A-Za-z0-9]{1,40}$",
    "a namespace ext<PascalCase>, such as extTeamTasks"
);

checked_string!(
    /// A language tag of a supported locale.
    LocaleTag,
    r"^[a-z]{2}(-[A-Z]{2})?$",
    "a language tag such as en or pt-BR"
);

checked_string!(
    /// A subscribable event name `<noun>.<verb>`.
    EventName,
    r"^[a-z][a-z-]*\.[a-z][a-z-]*$",
    "an event name such as session.opened"
);

checked_string!(
    /// A name from the shared Rox icon set.
    IconName,
    r"^[a-z][a-z0-9-]{0,62}$",
    "an icon name of the shared Rox icon set"
);

checked_string!(
    /// A catalog category.
    CategoryId,
    r"^[a-z][a-z0-9-]{0,30}[a-z0-9]$",
    "a category id of lower-case letters, digits and hyphens"
);

checked_string!(
    /// An SPDX license expression.
    SpdxExpression,
    r"^[A-Za-z0-9.+-]+( (AND|OR|WITH) [A-Za-z0-9.+-]+)*$",
    "an SPDX license expression such as MIT or Apache-2.0 OR MIT"
);

checked_string!(
    /// A host name pattern of a `network.connect` scope. `*.` covers one
    /// level of subdomains.
    HostPattern,
    r"^(\*\.)?[a-z0-9]([a-z0-9-]*[a-z0-9])?(\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)+$",
    "a host name such as api.example.com or *.example.com"
);

checked_string!(
    /// An https URL of an upstream repository.
    RepositoryUrl,
    r"^https://[^\s]+$",
    "an https URL"
);

checked_string!(
    /// A full git commit id.
    CommitId,
    r"^[0-9a-f]{40}$",
    "a 40-character lower-case hex commit id"
);

checked_string!(
    /// A relative path inside the upstream repository.
    RelativePath,
    r"^[A-Za-z0-9_][A-Za-z0-9._/-]{0,255}$",
    "a relative path without a leading slash"
);

checked_string!(
    /// The SHA-256 content hash of a release, wire form `sha256:<64 hex>`.
    ContentHash,
    r"^sha256:[0-9a-f]{64}$",
    "sha256: followed by 64 lower-case hex digits"
);

checked_string!(
    /// An allowlisted CSS custom property name for a reversible `styleSlot` contribution.
    /// Restricted to `--rox-chat-*` and `--rox-ext-*` so packages cannot overwrite shell layout tokens.
    CssTokenName,
    r"^--rox-(chat|ext)-[a-z0-9-]{1,48}$",
    "a CSS custom property starting with --rox-chat- or --rox-ext-"
);

checked_string!(
    /// An exact remote MCP tool name declared in `remoteMcp`. No wildcards or patterns.
    McpToolName,
    r"^[A-Za-z0-9][A-Za-z0-9_.:/-]{0,127}$",
    "an exact remote MCP tool name without spaces or wildcards"
);

checked_string!(
    /// The `@` handle a bot template asks for.
    BotHandle,
    r"^[a-z0-9][a-z0-9_-]{0,63}$",
    "a handle of 1 to 64 lower-case letters, digits, hyphens and underscores"
);

checked_string!(
    /// A picture inside the manifest, so the release hash covers it.
    AvatarData,
    r"^data:image/(png|webp|jpeg);base64,[A-Za-z0-9+/]+={0,2}$",
    "a base64 data URL of a PNG, WebP or JPEG image"
);

checked_string!(
    /// The slug of an app a person connects, such as `gmail`.
    ConnectionId,
    r"^[a-z0-9][a-z0-9_-]{0,63}$",
    "an app slug of lower-case letters, digits, hyphens and underscores"
);

checked_string!(
    /// The id of a skill every person has: a built-in one or a package's.
    SkillId,
    r"^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$",
    "a skill id as a lower-case UUID"
);

checked_string!(
    /// A cron expression as routines store it.
    CronExpression,
    r"^[0-9A-Za-z*?/,-]+( [0-9A-Za-z*?/,-]+){5,6}$",
    "a cron expression of 6 or 7 fields: second minute hour day month weekday [year]"
);

impl PackageId {
    /// The publisher part, before the dot.
    pub fn publisher(&self) -> &str {
        self.0
            .split_once('.')
            .map_or("", |(publisher, _)| publisher)
    }
}

impl RelativePath {
    /// True when a segment is `.` or `..`, which the pattern alone admits.
    pub fn escapes(&self) -> bool {
        self.0
            .split('/')
            .any(|segment| segment == "." || segment == "..")
    }
}

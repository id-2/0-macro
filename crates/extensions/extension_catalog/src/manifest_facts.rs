//! The facts of `rox-extension.json` that the catalog copies into `release.json` and compares.
//!
//! Full manifest validation belongs to `extension_manifest::decode_manifest`. The curator CLI
//! runs it before it reads these facts (see README, seam S1). This projection reads only the
//! listed fields and ignores the rest, so it never disagrees with the manifest owner about a
//! field the catalog does not use.

use serde::Deserialize;

use crate::canonical::from_json;
use crate::error::CatalogError;
use crate::model::{Compatibility, DeclaredDependency, ExecutionKind, Platform, Source};

/// Catalog-relevant facts of one manifest.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestFacts {
    /// `<publisher>.<name>`.
    pub id: String,
    /// Semver.
    pub version: String,
    /// `{ id, name }`.
    pub publisher: PublisherFacts,
    /// `{ rox, sdk }`.
    pub compatibility: Compatibility,
    /// Platforms.
    pub platforms: Vec<Platform>,
    /// `{ kind, ... }`.
    pub execution: ExecutionFacts,
    /// `[{ capability, ... }]`.
    pub permissions: Vec<PermissionFacts>,
    /// `[{ id, version, optional? }]`.
    #[serde(default)]
    pub dependencies: Vec<DeclaredDependency>,
    /// SPDX expression.
    pub license: String,
    /// Origin.
    pub source: Source,
    /// `{ namespace, supported }`.
    pub locales: LocaleFacts,
    /// `{ categories?, ... }`.
    pub display: DisplayFacts,
    /// Present for a bot template; `extension_manifest` checks what is inside.
    #[serde(default)]
    pub bot_template: Option<serde::de::IgnoredAny>,
}

/// The part of the manifest's `display` the catalog card repeats.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DisplayFacts {
    /// Category ids.
    #[serde(default)]
    pub categories: Vec<String>,
}

/// Manifest publisher.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct PublisherFacts {
    /// Publisher ID.
    pub id: String,
    /// Display name.
    pub name: String,
}

/// Manifest execution.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ExecutionFacts {
    /// `bundled` or `declarative`.
    pub kind: ExecutionKind,
}

/// One manifest permission.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct PermissionFacts {
    /// Capability name.
    pub capability: String,
}

/// Manifest locales.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LocaleFacts {
    /// Message namespace, `ext<Name>`.
    pub namespace: String,
    /// Supported locales; contains `en` and `ru`.
    pub supported: Vec<String>,
}

impl ManifestFacts {
    /// Reads the facts from manifest bytes.
    pub fn parse(bytes: &[u8]) -> Result<Self, CatalogError> {
        from_json(bytes, "rox-extension.json")
    }

    /// Validates the manifest with [`extension_manifest::decode_manifest_bytes`], then reads the
    /// facts. The curator CLI uses this, so a release never carries a manifest the host refuses.
    /// Problems are reported by code and path only; the manifest text is never quoted.
    pub fn parse_validated(bytes: &[u8]) -> Result<Self, CatalogError> {
        if let Err(problems) = extension_manifest::decode_manifest_bytes(bytes) {
            let listed: Vec<String> = problems
                .iter()
                .map(|problem| format!("{} at {}", problem.code.as_str(), problem.place))
                .collect();
            return Err(CatalogError::SchemaInvalid(format!(
                "rox-extension.json: {}",
                listed.join("; ")
            )));
        }
        Self::parse(bytes)
    }

    /// Sorted, deduplicated capability names.
    pub fn sorted_permissions(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .permissions
            .iter()
            .map(|permission| permission.capability.clone())
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// Module name in `crates/extension_packages`: the ID with `.` and `-` replaced by `_`.
    pub fn server_module_name(&self) -> String {
        self.id.replace(['.', '-'], "_")
    }
}

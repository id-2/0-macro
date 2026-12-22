//! The holder of each exclusive place of the effective set. The service picks
//! it so every client mounts the same package; a client never picks one.
//!
//! Human overrides (`extension_slot_holder_overrides`) are checked first:
//! `builtin` yields the place back to the built-in view, `<package_id>` picks
//! that package when enabled and claiming the place, and `auto` falls through
//! to Rule v1. Rule v1 chooses the smallest key `<package id>/<contribution id>`
//! among the enabled packages that claim the holder key; input order never matters.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use extension_manifest::{Contribution, ExtensionManifest, SlotId, SlotMode, holder_key};
use serde::{Deserialize, Serialize};

use crate::domain::models::PackageId;

/// Choice stored for one exclusive slot override.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotChoice {
    /// Follow Rule v1 automatic selection.
    Auto,
    /// Render the host built-in view instead of any extension.
    Builtin,
    /// Prefer the named package when it is enabled and claims the slot.
    Package(String),
}

impl SlotChoice {
    /// Canonical text stored in `extension_slot_holder_overrides.choice`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Auto => "auto",
            Self::Builtin => "builtin",
            Self::Package(package_id) => package_id.as_str(),
        }
    }

    /// Parse stored or wire text into a validated [`SlotChoice`].
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "auto" => Some(Self::Auto),
            "builtin" => Some(Self::Builtin),
            other => PackageId::parse(other)
                .ok()
                .map(|id| Self::Package(id.as_str().to_owned())),
        }
    }
}

impl Serialize for SlotChoice {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for SlotChoice {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Self::parse(&raw).ok_or_else(|| serde::de::Error::custom("invalid slot choice"))
    }
}

/// One persisted row of `extension_slot_holder_overrides`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotHolderOverride {
    /// Exclusive slot id.
    pub slot_id: String,
    /// Qualifier (empty string for unqualified slot).
    pub qualifier: String,
    /// Human choice (`auto`, `builtin`, or `<package_id>`).
    pub choice: SlotChoice,
    /// User id that saved the override.
    pub updated_by: String,
    /// Last update timestamp.
    pub updated_at: DateTime<Utc>,
}

impl SlotHolderOverride {
    /// Format as `<slot>` or `<slot>:<qualifier>` matching [`slot_holders`] keys.
    #[must_use]
    pub fn holder_key(&self) -> String {
        if self.qualifier.is_empty() {
            self.slot_id.clone()
        } else {
            format!("{}:{}", self.slot_id, self.qualifier)
        }
    }
}

/// One exclusive place a release claims.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotClaim {
    /// The contribution id inside the package.
    pub contribution_id: String,
    /// `<slot>` or `<slot>:<qualifier>`.
    pub holder_key: String,
}

/// The exclusive places a manifest claims, one row per holder key.
#[must_use]
pub fn slot_claims(manifest: &ExtensionManifest) -> Vec<SlotClaim> {
    manifest
        .contributions
        .iter()
        .flat_map(|contribution| match contribution {
            Contribution::Slot {
                id,
                slot,
                qualifiers,
                ..
            } if slot.mode() == SlotMode::Exclusive => claim_keys(*slot, qualifiers)
                .into_iter()
                .map(|holder_key| SlotClaim {
                    contribution_id: id.as_str().to_owned(),
                    holder_key,
                })
                .collect(),
            _ => Vec::new(),
        })
        .collect()
}

fn claim_keys(slot: SlotId, qualifiers: &[extension_manifest::LocalId]) -> Vec<String> {
    if qualifiers.is_empty() {
        vec![holder_key(slot, None)]
    } else {
        qualifiers
            .iter()
            .map(|qualifier| holder_key(slot, Some(qualifier.as_str())))
            .collect()
    }
}

/// `holder key -> <package id>/<contribution id>` over the enabled packages.
#[must_use]
pub fn slot_holders<'a>(
    packages: impl IntoIterator<Item = (&'a str, &'a [SlotClaim])>,
) -> BTreeMap<String, String> {
    let mut holders: BTreeMap<String, String> = BTreeMap::new();
    for (package_id, claims) in packages {
        for claim in claims {
            let key = format!("{package_id}/{}", claim.contribution_id);
            holders
                .entry(claim.holder_key.clone())
                .and_modify(|held| {
                    if key < *held {
                        held.clone_from(&key);
                    }
                })
                .or_insert(key);
        }
    }
    holders
}

/// Resolve `holder key -> <package id>/<contribution id>` checking human
/// overrides BEFORE Rule v1 lexicographic minimum.
///
/// - `SlotChoice::Builtin` removes the holder key so the built-in view mounts.
/// - `SlotChoice::Package(pkg)` picks the smallest `<pkg>/<contribution_id>`
///   among enabled claims for that key; falls back to Rule v1 if `pkg` does not
///   claim the key.
/// - `SlotChoice::Auto` keeps Rule v1 selection.
#[must_use]
pub fn slot_holders_with_overrides<'a>(
    packages: impl IntoIterator<Item = (&'a str, &'a [SlotClaim])>,
    overrides: &[SlotHolderOverride],
) -> BTreeMap<String, String> {
    let collected: Vec<(&'a str, &'a [SlotClaim])> = packages.into_iter().collect();
    let mut holders = slot_holders(collected.iter().copied());
    for entry in overrides {
        let key = entry.holder_key();
        match &entry.choice {
            SlotChoice::Auto => {}
            SlotChoice::Builtin => {
                holders.remove(&key);
            }
            SlotChoice::Package(preferred_pkg) => {
                let preferred = collected
                    .iter()
                    .filter(|(pkg, _)| *pkg == preferred_pkg.as_str())
                    .flat_map(|(pkg, claims)| {
                        claims
                            .iter()
                            .filter(|claim| claim.holder_key == key)
                            .map(move |claim| format!("{pkg}/{}", claim.contribution_id))
                    })
                    .min();
                if let Some(winner) = preferred {
                    holders.insert(key, winner);
                }
            }
        }
    }
    holders
}

/// List all enabled candidate package ids per holder key, sorted ascending.
#[must_use]
pub fn slot_candidates<'a>(
    packages: impl IntoIterator<Item = (&'a str, &'a [SlotClaim])>,
) -> BTreeMap<String, Vec<String>> {
    let mut candidates: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (package_id, claims) in packages {
        for claim in claims {
            candidates
                .entry(claim.holder_key.clone())
                .or_default()
                .push(package_id.to_owned());
        }
    }
    for list in candidates.values_mut() {
        list.sort();
        list.dedup();
    }
    candidates
}

#[cfg(test)]
mod test {
    use super::*;

    fn claim(id: &str, key: &str) -> SlotClaim {
        SlotClaim {
            contribution_id: id.to_owned(),
            holder_key: key.to_owned(),
        }
    }

    fn override_row(slot_id: &str, qualifier: &str, choice: SlotChoice) -> SlotHolderOverride {
        SlotHolderOverride {
            slot_id: slot_id.to_owned(),
            qualifier: qualifier.to_owned(),
            choice,
            updated_by: "macro|owner@example.test".to_owned(),
            updated_at: DateTime::UNIX_EPOCH,
        }
    }

    #[test]
    fn two_holders_in_either_order_give_one_winner() {
        let a = vec![claim("block", "chat-code-block")];
        let b = vec![claim("block", "chat-code-block")];
        let forward = slot_holders([("p.a", a.as_slice()), ("p.b", b.as_slice())]);
        let reverse = slot_holders([("p.b", b.as_slice()), ("p.a", a.as_slice())]);
        assert_eq!(forward, reverse);
        assert_eq!(forward["chat-code-block"], "p.a/block");
    }

    #[test]
    fn a_qualifier_is_held_on_its_own() {
        let a = vec![claim("sql", "chat-code-block:sql")];
        let b = vec![
            claim("any", "chat-code-block"),
            claim("pdf", "document-preview:pdf"),
        ];
        let holders = slot_holders([("p.b", b.as_slice()), ("p.a", a.as_slice())]);
        assert_eq!(holders["chat-code-block:sql"], "p.a/sql");
        assert_eq!(holders["chat-code-block"], "p.b/any");
        assert_eq!(holders["document-preview:pdf"], "p.b/pdf");
    }

    #[test]
    fn human_override_beats_lexicographic_min_and_supports_builtin() {
        let a = vec![claim("block", "chat-code-block")];
        let b = vec![claim("block", "chat-code-block")];
        let pkgs = [("p.a", a.as_slice()), ("p.b", b.as_slice())];

        let preferred = slot_holders_with_overrides(
            pkgs,
            &[override_row(
                "chat-code-block",
                "",
                SlotChoice::Package("p.b".to_owned()),
            )],
        );
        assert_eq!(preferred["chat-code-block"], "p.b/block");

        let builtin = slot_holders_with_overrides(
            pkgs,
            &[override_row("chat-code-block", "", SlotChoice::Builtin)],
        );
        assert!(!builtin.contains_key("chat-code-block"));

        let auto = slot_holders_with_overrides(
            pkgs,
            &[override_row("chat-code-block", "", SlotChoice::Auto)],
        );
        assert_eq!(auto["chat-code-block"], "p.a/block");

        let missing = slot_holders_with_overrides(
            pkgs,
            &[override_row(
                "chat-code-block",
                "",
                SlotChoice::Package("p.missing".to_owned()),
            )],
        );
        assert_eq!(missing["chat-code-block"], "p.a/block");
    }

    #[test]
    fn slot_choice_round_trips_wire_values() {
        assert_eq!(SlotChoice::parse("auto"), Some(SlotChoice::Auto));
        assert_eq!(SlotChoice::parse("builtin"), Some(SlotChoice::Builtin));
        assert_eq!(
            SlotChoice::parse("rox.team-tasks"),
            Some(SlotChoice::Package("rox.team-tasks".to_owned()))
        );
        assert_eq!(SlotChoice::parse("Invalid!"), None);
    }

    #[test]
    fn a_manifest_claims_only_its_exclusive_places() {
        let manifest = extension_manifest::decode_manifest(&serde_json::json!({
            "manifestVersion": "0.2",
            "id": "rox.slot-claims",
            "publisher": { "id": "rox", "name": "Rox" },
            "version": "0.2.0",
            "display": {
                "nameKey": "card_name",
                "summaryKey": "card_summary",
                "descriptionKey": "card_description"
            },
            "compatibility": {
                "rox": { "min": "2026.4.28.0", "below": "2027.1.0.0" },
                "sdk": { "min": "0.2.0", "below": "0.3.0" }
            },
            "platforms": ["web"],
            "locales": { "namespace": "extSlotClaims", "supported": ["en", "ru"] },
            "execution": { "kind": "bundled", "web": true, "server": false },
            "contributions": [
                { "kind": "slot", "id": "code", "titleKey": "t", "slot": "chat-code-block",
                  "mode": "exclusive", "qualifiers": ["sql", "ts"], "handler": "code" },
                { "kind": "slot", "id": "card", "titleKey": "t", "slot": "task-card",
                  "mode": "exclusive", "handler": "card" },
                { "kind": "slot", "id": "status", "titleKey": "t", "slot": "status-bar-item",
                  "mode": "additive", "handler": "status" }
            ],
            "permissions": [
                { "capability": "messages.read", "reasonKey": "r", "optional": true },
                { "capability": "tasks.read", "reasonKey": "r" }
            ],
            "license": "MIT",
            "source": { "kind": "original" }
        }))
        .expect("manifest decodes");
        let keys: Vec<_> = slot_claims(&manifest)
            .into_iter()
            .map(|claim| claim.holder_key)
            .collect();
        assert_eq!(
            keys,
            ["chat-code-block:sql", "chat-code-block:ts", "task-card"]
        );
    }
}

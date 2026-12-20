//! The holder of each exclusive place of the effective set. The service picks
//! it so every client mounts the same package; a client never picks one.
//!
//! Rule v1: the smallest key `<package id>/<contribution id>` among the
//! enabled packages that claim the holder key. The input order never matters.

use std::collections::BTreeMap;

use extension_manifest::{Contribution, ExtensionManifest, SlotId, SlotMode, holder_key};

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

#[cfg(test)]
mod test {
    use super::*;

    fn claim(id: &str, key: &str) -> SlotClaim {
        SlotClaim {
            contribution_id: id.to_owned(),
            holder_key: key.to_owned(),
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

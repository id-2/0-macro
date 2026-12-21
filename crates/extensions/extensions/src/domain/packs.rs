//! Extension packs and bundles (U19).
//!
//! A pack groups related packages so a profile can install them atomically as a
//! single plan and roll back every newly installed package in reverse order if
//! any step fails or the user reverts the bundle.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::domain::models::{ChangeKind, MAX_CHANGES_PER_PLAN, PackageId};

/// Named collection of extension package ids installed together.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionPack {
    /// Stable pack slug, e.g. `agents-starter`.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Short summary.
    pub description: String,
    /// Packages included in install order.
    pub packages: Vec<PackageId>,
}

/// One step of an atomic pack install or rollback plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackPlanStep {
    /// Package targeted by this step.
    pub package_id: PackageId,
    /// Action (`install` for forward plan, `remove` for rollback plan).
    pub kind: ChangeKind,
}

/// Forward install plan paired with its reverse-order rollback plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackPlan {
    /// Pack identifier.
    pub pack_id: String,
    /// Forward install steps for packages not yet installed.
    pub steps: Vec<PackPlanStep>,
    /// Reverse-order removal steps restoring the profile if apply fails or is undone.
    pub rollback_steps: Vec<PackPlanStep>,
    /// Packages declared by the pack that are unavailable in this catalog.
    pub missing_packages: Vec<PackageId>,
    /// Packages already installed in the profile (skipped by the plan).
    pub already_installed: Vec<PackageId>,
}

/// Build an atomic install plan and paired rollback plan for `pack`.
///
/// Only packages present in `available` and absent from `installed` enter
/// `steps`. The list is capped at [`MAX_CHANGES_PER_PLAN`]; rollback steps run
/// in strict reverse order over the newly planned packages.
#[must_use]
pub fn build_pack_install_plan(
    pack: &ExtensionPack,
    installed: &BTreeSet<PackageId>,
    available: &BTreeSet<PackageId>,
) -> PackPlan {
    let mut seen = BTreeSet::new();
    let mut steps = Vec::new();
    let mut missing_packages = Vec::new();
    let mut already_installed = Vec::new();

    for package_id in &pack.packages {
        if !seen.insert(package_id.clone()) {
            continue;
        }
        if !available.contains(package_id) {
            missing_packages.push(package_id.clone());
            continue;
        }
        if installed.contains(package_id) {
            already_installed.push(package_id.clone());
            continue;
        }
        if steps.len() < MAX_CHANGES_PER_PLAN {
            steps.push(PackPlanStep {
                package_id: package_id.clone(),
                kind: ChangeKind::Install,
            });
        }
    }

    let rollback_steps = build_pack_rollback_plan(
        &steps
            .iter()
            .map(|step| step.package_id.clone())
            .collect::<Vec<_>>(),
    );

    PackPlan {
        pack_id: pack.id.clone(),
        steps,
        rollback_steps,
        missing_packages,
        already_installed,
    }
}

/// Build reverse-order removal steps for every package installed by a pack.
#[must_use]
pub fn build_pack_rollback_plan(applied: &[PackageId]) -> Vec<PackPlanStep> {
    applied
        .iter()
        .rev()
        .map(|package_id| PackPlanStep {
            package_id: package_id.clone(),
            kind: ChangeKind::Remove,
        })
        .collect()
}

/// Built-in curated starter packs filtered at runtime against the live catalog.
#[must_use]
pub fn builtin_packs() -> Vec<ExtensionPack> {
    let parse_all = |ids: &[&str]| -> Vec<PackageId> {
        ids.iter()
            .filter_map(|raw| PackageId::parse(raw).ok())
            .collect()
    };
    vec![
        ExtensionPack {
            id: "agent-observability".to_owned(),
            name: "Agent Observability".to_owned(),
            description: "Inspect agent runs, activity, and work progress together.".to_owned(),
            packages: parse_all(&[
                "rox.activity-board",
                "rox.agent-graph",
                "rox.work-progress",
            ]),
        },
        ExtensionPack {
            id: "knowledge-workflow".to_owned(),
            name: "Knowledge Workflow".to_owned(),
            description: "Shared notes, project memory, and session titles.".to_owned(),
            packages: parse_all(&[
                "rox.shared-notes",
                "rox.project-memory",
                "rox.ext.conversation-titles",
            ]),
        },
    ]
}

#[cfg(test)]
mod test {
    use super::*;

    fn pkg(raw: &str) -> PackageId {
        PackageId::parse(raw).expect("valid package id")
    }

    #[test]
    fn builds_forward_and_reverse_rollback_plans() {
        let pack = ExtensionPack {
            id: "demo".to_owned(),
            name: "Demo".to_owned(),
            description: "Demo pack".to_owned(),
            packages: vec![
                pkg("rox.first"),
                pkg("rox.second"),
                pkg("rox.installed"),
                pkg("rox.missing"),
                pkg("rox.first"),
            ],
        };
        let installed = BTreeSet::from([pkg("rox.installed")]);
        let available = BTreeSet::from([pkg("rox.first"), pkg("rox.second"), pkg("rox.installed")]);

        let plan = build_pack_install_plan(&pack, &installed, &available);
        assert_eq!(
            plan.steps
                .iter()
                .map(|s| s.package_id.as_str())
                .collect::<Vec<_>>(),
            vec!["rox.first", "rox.second"]
        );
        assert_eq!(
            plan.rollback_steps
                .iter()
                .map(|s| (s.package_id.as_str(), s.kind))
                .collect::<Vec<_>>(),
            vec![
                ("rox.second", ChangeKind::Remove),
                ("rox.first", ChangeKind::Remove),
            ]
        );
        assert_eq!(plan.missing_packages, vec![pkg("rox.missing")]);
        assert_eq!(plan.already_installed, vec![pkg("rox.installed")]);
    }
}
//! Extension dependency graph checks and `waiting_dependency` activation state (U13).
//!
//! Calls `extension_manifest::validate::check_set` during planning so cycles,
//! conflicts, version mismatches, missing dependencies, and tool collisions are
//! surfaced consistently between manifest validation and install planning.

use std::collections::{BTreeSet, VecDeque};

use extension_manifest::{ExtensionManifest, Problem, check_set};
use serde::{Deserialize, Serialize};

/// Activation state label reported when a required dependency is missing or disabled.
pub const WAITING_DEPENDENCY_STATE: &str = "waiting_dependency";

/// One directed dependency edge from an installed package to a dependency.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionDependencyEdge)]
pub struct DependencyEdge {
    /// Package id this install depends on.
    pub to_package: String,
    /// Whether the dependency is optional.
    pub optional: bool,
    /// Whether the dependency is currently installed and enabled in the profile.
    pub satisfied: bool,
}

/// Summary of checking one candidate manifest against a profile's existing manifests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DependencyCheckOutcome {
    /// Validation problems reported by `extension_manifest::validate::check_set`.
    pub problems: Vec<Problem>,
    /// Required dependencies missing or disabled among enabled packages.
    pub waiting_dependencies: Vec<String>,
}

/// Run `extension_manifest::validate::check_set` for `candidate` against `profile`.
#[must_use]
pub fn check_plan_set(profile: &[ExtensionManifest], candidate: &ExtensionManifest) -> Vec<Problem> {
    check_set(profile, candidate)
}

/// Check `candidate` against `profile` and report both set problems and any
/// required dependencies not currently enabled.
#[must_use]
pub fn evaluate_candidate(
    profile: &[ExtensionManifest],
    candidate: &ExtensionManifest,
    enabled_packages: &BTreeSet<String>,
) -> DependencyCheckOutcome {
    let problems = check_set(profile, candidate);
    let waiting_dependencies = candidate
        .dependencies
        .iter()
        .filter(|dep| !dep.optional && !enabled_packages.contains(dep.id.as_str()))
        .map(|dep| dep.id.as_str().to_owned())
        .collect();
    DependencyCheckOutcome {
        problems,
        waiting_dependencies,
    }
}

/// Compute transitive dependencies that are not yet installed in the profile.
///
/// Uses BFS with cycle protection and returns a sorted, deduplicated list
/// excluding `roots` themselves.
#[must_use]
pub fn resolve_new_dependencies(
    roots: &[String],
    installed: &BTreeSet<String>,
    lookup: impl Fn(&str) -> Vec<String>,
) -> Vec<String> {
    let root_set: BTreeSet<&str> = roots.iter().map(String::as_str).collect();
    let mut visited: BTreeSet<String> = roots.iter().cloned().collect();
    let mut queue: VecDeque<String> = roots.iter().cloned().collect();
    let mut missing = BTreeSet::new();

    while let Some(current) = queue.pop_front() {
        for dep in lookup(&current) {
            if visited.insert(dep.clone()) {
                if !root_set.contains(dep.as_str()) && !installed.contains(dep.as_str()) {
                    missing.insert(dep.clone());
                }
                queue.push_back(dep);
            }
        }
    }

    missing.into_iter().collect()
}

/// Build dependency edge diagnostics for one package given its declared
/// dependency ids and the set of currently enabled packages in the profile.
#[must_use]
pub fn dependency_edges(
    dependencies: &[String],
    enabled_packages: &BTreeSet<String>,
) -> Vec<DependencyEdge> {
    dependencies
        .iter()
        .map(|dep| DependencyEdge {
            to_package: dep.clone(),
            optional: false,
            satisfied: enabled_packages.contains(dep.as_str()),
        })
        .collect()
}

/// Whether an install must report `waiting_dependency` because at least one
/// required dependency is missing or disabled.
#[must_use]
pub fn is_waiting_dependency(dependencies: &[String], enabled_packages: &BTreeSet<String>) -> bool {
    dependencies
        .iter()
        .any(|dep| !enabled_packages.contains(dep.as_str()))
}

/// Resolve the runtime activation state string separating durable DB state
/// (`saved_state`) from live dependency/enablement state.
#[must_use]
pub fn activation_state_for(
    saved_state: &str,
    enabled: bool,
    dependencies: &[String],
    enabled_packages: &BTreeSet<String>,
) -> &'static str {
    if saved_state == "needs_attention" {
        return "failed";
    }
    if saved_state == "removed" {
        return "removed";
    }
    if !enabled {
        return "disabled";
    }
    if is_waiting_dependency(dependencies, enabled_packages) {
        return WAITING_DEPENDENCY_STATE;
    }
    "active"
}

#[cfg(test)]
mod test {
    use super::*;
    use extension_manifest::ProblemCode;

    fn manifest_with_deps(id: &str, deps: &[&str]) -> ExtensionManifest {
        let deps_json: Vec<serde_json::Value> = deps
            .iter()
            .map(|dep| {
                serde_json::json!({
                    "id": dep,
                    "version": { "min": "0.1.0", "below": "2.0.0" }
                })
            })
            .collect();
        extension_manifest::decode_manifest(&serde_json::json!({
            "manifestVersion": "0.2",
            "id": id,
            "publisher": { "id": "rox", "name": "Rox" },
            "version": "1.0.0",
            "display": {
                "nameKey": "n",
                "summaryKey": "s",
                "descriptionKey": "d"
            },
            "compatibility": {
                "rox": { "min": "2026.4.28.0", "below": "2027.1.0.0" },
                "sdk": { "min": "0.2.0", "below": "0.3.0" }
            },
            "platforms": ["web"],
            "locales": { "namespace": "extTest", "supported": ["en", "ru"] },
            "execution": { "kind": "declarative" },
            "contributions": [
                {
                    "kind": "agentInstructions",
                    "id": "hint",
                    "titleKey": "n",
                    "text": "Keep answers concise."
                }
            ],
            "permissions": [],
            "dependencies": deps_json,
            "license": "MIT",
            "source": { "kind": "original" }
        }))
        .expect("manifest decodes")
    }

    #[test]
    fn check_plan_set_reports_missing_and_cycle() {
        let a = manifest_with_deps("rox.alpha", &["rox.beta"]);
        let b = manifest_with_deps("rox.beta", &["rox.alpha"]);

        let missing = check_plan_set(&[], &a);
        assert!(
            missing
                .iter()
                .any(|p| p.code == ProblemCode::DependencyMissing)
        );

        let cycle = check_plan_set(&[a], &b);
        assert!(
            cycle
                .iter()
                .any(|p| p.code == ProblemCode::DependencyCycle)
        );
    }

    #[test]
    fn resolve_new_dependencies_walks_transitively_without_looping() {
        let installed = BTreeSet::from(["rox.already".to_owned()]);
        let new_deps = resolve_new_dependencies(&["rox.root".to_owned()], &installed, |pkg| {
            match pkg {
                "rox.root" => vec!["rox.mid".to_owned(), "rox.already".to_owned()],
                "rox.mid" => vec!["rox.leaf".to_owned(), "rox.root".to_owned()],
                _ => Vec::new(),
            }
        });
        assert_eq!(new_deps, vec!["rox.leaf".to_owned(), "rox.mid".to_owned()]);
    }

    #[test]
    fn activation_state_marks_waiting_dependency_when_required_dep_disabled() {
        let enabled = BTreeSet::from(["rox.root".to_owned()]);
        let deps = vec!["rox.core".to_owned()];
        assert_eq!(
            activation_state_for("installed", true, &deps, &enabled),
            WAITING_DEPENDENCY_STATE
        );
        let both = BTreeSet::from(["rox.root".to_owned(), "rox.core".to_owned()]);
        assert_eq!(
            activation_state_for("installed", true, &deps, &both),
            "active"
        );
        assert_eq!(
            activation_state_for("needs_attention", true, &[], &both),
            "failed"
        );
    }
}
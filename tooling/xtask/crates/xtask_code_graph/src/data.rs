//! Reads the files that declare things: Cargo and npm packages, TypeScript
//! aliases, OpenAPI specifications and extension manifests.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use serde_json::Value;

use crate::link::rust::Crate;
use crate::link::typescript::{Aliases, NodePackage};

/// An operation of a committed specification.
#[derive(Debug, Clone, PartialEq)]
pub struct Operation {
    pub service: String,
    pub verb: String,
    pub path: String,
    pub id: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Manifest {
    pub id: String,
    pub version: String,
    pub locales: Locales,
    pub contributions: Vec<Contribution>,
    pub permissions: Vec<Permission>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Locales {
    pub namespace: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Contribution {
    pub kind: String,
    pub id: String,
    pub handler: Option<String>,
    pub title_key: Option<String>,
    pub description: Option<String>,
    /// `readonly`, `write` or `destructive`, as the author states it.
    pub hint: Option<String>,
    pub requires: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Permission {
    pub capability: String,
    pub reason_key: Option<String>,
    pub optional: bool,
    pub scope: Value,
}

fn parent(path: &str) -> String {
    path.rsplit_once('/')
        .map_or_else(String::new, |(parent, _)| parent.to_string())
}

/// Workspace dependencies whose name in code is not the package's.
pub fn renamed_dependencies(root: &str) -> BTreeMap<String, String> {
    let manifest: toml::Table = root.parse().unwrap_or_default();
    let dependencies = manifest
        .get("workspace")
        .and_then(|w| w.get("dependencies"))
        .and_then(toml::Value::as_table);

    dependencies
        .into_iter()
        .flatten()
        .filter_map(|(name, value)| {
            let real = value.get("package")?.as_str()?;
            Some((name.clone(), real.to_string()))
        })
        .collect()
}

pub fn cargo_package(path: &str, text: &str, renamed: &BTreeMap<String, String>) -> Option<Crate> {
    let manifest: toml::Table = text.parse().ok()?;
    let package = manifest.get("package")?.get("name")?.as_str()?;
    let library = manifest
        .get("lib")
        .and_then(|lib| lib.get("name"))
        .and_then(toml::Value::as_str)
        .unwrap_or(package);

    let mut dependencies = BTreeSet::new();
    for table in dependency_tables(&manifest) {
        dependencies.extend(table.iter().map(|(name, value)| {
            // `alias = { package = "real" }`; code writes the alias.
            let real = value
                .get("package")
                .and_then(toml::Value::as_str)
                .or_else(|| renamed.get(name).map(String::as_str));
            real.unwrap_or(name).replace('-', "_")
        }));
    }

    let dir = parent(path);
    let programs = ["bin", "test"]
        .into_iter()
        .filter_map(|kind| manifest.get(kind)?.as_array())
        .flatten()
        .filter_map(|program| program.get("path")?.as_str())
        .map(|file| format!("{dir}/{file}"))
        .collect();

    Some(Crate {
        name: library.replace('-', "_"),
        package: package.to_string(),
        dir,
        dependencies,
        programs,
    })
}

fn dependency_tables(manifest: &toml::Table) -> Vec<&toml::Table> {
    let kinds = ["dependencies", "dev-dependencies", "build-dependencies"];
    let targets = manifest
        .get("target")
        .and_then(toml::Value::as_table)
        .into_iter()
        .flat_map(|t| t.values().filter_map(toml::Value::as_table));

    std::iter::once(manifest)
        .chain(targets)
        .flat_map(|table| kinds.iter().filter_map(|kind| table.get(*kind)?.as_table()))
        .collect()
}

pub fn npm_package(path: &str, text: &str) -> Option<NodePackage> {
    let package: Value = serde_json::from_str(text).ok()?;
    let test_script = package
        .pointer("/scripts/test")
        .and_then(Value::as_str)
        .map(str::to_string);
    let mut exports = BTreeMap::new();

    match package.get("exports") {
        Some(Value::String(only)) => {
            exports.insert(".".to_string(), only.clone());
        }
        Some(Value::Object(entries)) => {
            for (name, target) in entries.iter().filter(|(name, _)| name.starts_with('.')) {
                if let Some(target) = export_target(target) {
                    exports.insert(name.clone(), target.to_string());
                }
            }
        }
        _ => {}
    }
    if exports.is_empty()
        && let Some(main) = package.get("main").and_then(Value::as_str)
    {
        exports.insert(".".to_string(), main.to_string());
    }

    Some(NodePackage {
        name: package
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        dir: parent(path),
        exports,
        test_script,
    })
}

fn export_target(value: &Value) -> Option<&str> {
    match value {
        Value::String(target) => Some(target),
        Value::Object(conditions) => ["types", "import", "default"]
            .iter()
            .find_map(|condition| export_target(conditions.get(*condition)?)),
        _ => None,
    }
}

pub fn aliases(path: &str, text: &str) -> Option<Aliases> {
    let config = crate::extract::loose_json(text)?;
    let options = config.get("compilerOptions")?;
    let base = options
        .get("baseUrl")
        .and_then(Value::as_str)
        .unwrap_or(".");
    let paths = options.get("paths")?.as_object()?;

    Some(Aliases {
        dir: parent(path),
        paths: paths
            .iter()
            .map(|(pattern, targets)| {
                let targets = targets.as_array().into_iter().flatten();
                let targets = targets
                    .filter_map(Value::as_str)
                    .map(|target| format!("{base}/{target}"))
                    .collect();
                (pattern.clone(), targets)
            })
            .collect(),
    })
}

pub fn operations(path: &str, text: &str) -> Option<Vec<Operation>> {
    let service = path.rsplit('/').next()?.strip_suffix(".json")?;
    let specification: Value = serde_json::from_str(text).ok()?;
    let mut operations = Vec::new();

    for (route, verbs) in specification.get("paths")?.as_object()? {
        for (verb, operation) in verbs.as_object()? {
            let Some(id) = operation.get("operationId").and_then(Value::as_str) else {
                continue;
            };
            operations.push(Operation {
                service: service.to_string(),
                verb: verb.to_uppercase(),
                path: route.clone(),
                id: id.to_string(),
            });
        }
    }

    Some(operations)
}

pub fn manifest(text: &str) -> Option<Manifest> {
    serde_json::from_str(text).ok()
}

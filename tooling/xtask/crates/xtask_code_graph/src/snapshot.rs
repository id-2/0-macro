//! One revision of the repository: facts of the code and text of the data files.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use rootcause::{Report, prelude::ResultExt, report};

use crate::extract::{self, Language};
use crate::facts::FileFacts;
use crate::repo::{Blob, Repo};

/// Deeply nested code recurses once per level.
const WORKER_STACK_BYTES: usize = 256 << 20;

pub const GENERATED: &str = "generated TypeScript";

/// Facts by path and content, shared by the revisions of one run.
pub type FactCache = HashMap<Blob, Arc<FileFacts>>;

pub struct Snapshot {
    pub commit: String,
    /// Every regular file of the commit.
    pub paths: Vec<String>,
    pub code: BTreeMap<String, Arc<FileFacts>>,
    pub data: BTreeMap<String, String>,
    /// Code left out on purpose, by reason.
    pub skipped: BTreeMap<&'static str, usize>,
    /// Code the parser gave up on.
    pub unreadable: Vec<String>,
}

impl Snapshot {
    pub fn load(repo: &Repo, commit: &str, cache: &mut FactCache) -> Result<Self, Report> {
        let files = repo.files(commit)?;
        let mut skipped = BTreeMap::new();
        let mut code = Vec::new();
        let mut data = Vec::new();

        for file in &files {
            if let Some(reason) = skip_reason(&file.path) {
                if extract::language(&file.path).is_some() {
                    *skipped.entry(reason).or_default() += 1;
                }
            } else if extract::language(&file.path).is_some() {
                code.push(file.clone());
            } else if is_data(&file.path) {
                data.push(file.clone());
            }
        }

        let unknown: Vec<Blob> = code
            .iter()
            .filter(|b| !cache.contains_key(*b))
            .cloned()
            .collect();
        let oids: Vec<String> = unknown.iter().chain(&data).map(|b| b.oid.clone()).collect();
        let texts = repo.read(&oids)?;
        let (facts, unreadable) = extract_all(&unknown, &texts)?;
        cache.extend(facts);

        Ok(Self {
            commit: commit.to_string(),
            code: code
                .iter()
                .filter_map(|b| Some((b.path.clone(), cache.get(b)?.clone())))
                .collect(),
            data: data
                .iter()
                .filter_map(|b| Some((b.path.clone(), texts.get(&b.oid)?.clone())))
                .collect(),
            paths: files.into_iter().map(|b| b.path).collect(),
            skipped,
            unreadable,
        })
    }
}

/// Why a file is not read, when it is left out on purpose.
pub fn skip_reason(path: &str) -> Option<&'static str> {
    let has_part = |wanted: &str| path.split('/').any(|part| part == wanted);
    let is_typescript = extract::language(path) == Some(Language::TypeScript);

    if path.starts_with("vendor/") || has_part("node_modules") {
        Some("third-party code")
    } else if is_typescript && (has_part("generated") || path.ends_with(".gen.ts")) {
        Some(GENERATED)
    } else if has_part("testdata") {
        Some("test data")
    } else {
        None
    }
}

fn is_data(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);

    matches!(name, "Cargo.toml" | "package.json" | "rox-extension.json")
        || (name.starts_with("tsconfig") && name.ends_with(".json"))
        || name.ends_with(".sql")
        || (path.starts_with("packages/sdk/specs/") && name.ends_with(".json"))
        || (path.starts_with("extensions/locales/") && name.ends_with(".json"))
}

type Extracted = (Vec<(Blob, Arc<FileFacts>)>, Vec<String>);

fn extract_all(files: &[Blob], texts: &HashMap<String, String>) -> Result<Extracted, Report> {
    let next = AtomicUsize::new(0);
    let work = || {
        let mut facts = Vec::new();
        let mut unreadable = Vec::new();
        while let Some(file) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
            let found = texts
                .get(&file.oid)
                .and_then(|text| extract::extract(&file.path, text));
            match found {
                Some(found) => facts.push((file.clone(), Arc::new(found))),
                None => unreadable.push(file.path.clone()),
            }
        }
        (facts, unreadable)
    };

    let parts = in_parallel(work)?;
    let mut facts = Vec::with_capacity(files.len());
    let mut unreadable = Vec::new();
    for (part, unread) in parts {
        facts.extend(part);
        unreadable.extend(unread);
    }
    unreadable.sort();

    Ok((facts, unreadable))
}

/// Runs the same worker on every core.
pub fn in_parallel<T: Send>(work: impl Fn() -> T + Sync) -> Result<Vec<T>, Report> {
    let workers = std::thread::available_parallelism().map_or(1, usize::from);

    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                std::thread::Builder::new()
                    .stack_size(WORKER_STACK_BYTES)
                    .spawn_scoped(scope, &work)
            })
            .collect::<Result<_, _>>()
            .context("could not start a worker")?;

        handles
            .into_iter()
            .map(|handle| handle.join().map_err(|_| report!("a worker stopped")))
            .collect()
    })
}

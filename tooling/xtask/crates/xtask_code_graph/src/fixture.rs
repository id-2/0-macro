//! A small repository in the layout of this one, for tests.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use crate::extract;
use crate::link::{self, Linked};
use crate::rules::Rules;
use crate::snapshot::Snapshot;

pub const REPOSITORY: &str = "crates/notes/outbound/src/lib.rs";
pub const SERVICE: &str = "crates/notes/core/src/lib.rs";
pub const MANIFEST: &str = "extensions/rox.notes/rox-extension.json";
pub const MIGRATION: &str = "crates/rox_db/rox_db_client/migrations/20260101000000_notes.sql";

const FILES: [(&str, &str); 20] = [
    ("Cargo.toml", "[workspace]\n"),
    (
        "crates/notes/core/Cargo.toml",
        "[package]\nname = \"notes_core\"\n",
    ),
    (SERVICE, include_str!("fixture/core.rs.txt")),
    (
        "crates/notes/core/src/test.rs",
        include_str!("fixture/core_test.rs.txt"),
    ),
    (
        "crates/notes/outbound/Cargo.toml",
        "[package]\nname = \"notes_outbound\"\n[dependencies]\nnotes_core = \"1\"\n",
    ),
    (REPOSITORY, include_str!("fixture/outbound.rs.txt")),
    (
        "crates/notes/outbound/src/test.rs",
        "use super::*;\n\n#[test]\nfn deletes_a_note() {\n    let notes = PgNotes::new();\n    notes.delete(1);\n}\n",
    ),
    (
        "crates/notes/inbound/Cargo.toml",
        "[package]\nname = \"notes_inbound\"\n[dependencies]\nnotes_core = \"1\"\nnotes_outbound = \"1\"\n",
    ),
    (
        "crates/notes/inbound/src/lib.rs",
        include_str!("fixture/inbound.rs.txt"),
    ),
    (
        "crates/notes/inbound/src/test.rs",
        "use super::*;\n\n#[test]\nfn refuses_a_stranger() {\n    delete_note(state());\n}\n",
    ),
    (
        "packages/sdk/specs/storage.json",
        r#"{"paths": {"/notes/{id}": {"delete": {"operationId": "delete_note"}}}}"#,
    ),
    ("packages/sdk/package.json", r#"{"name": "@rox-one/sdk"}"#),
    (
        "packages/sdk/src/notes.ts",
        "export class Notes {\n  remove(id: string) {\n    return this.client.storage.deleteNote({ path: { id } });\n  }\n}\n",
    ),
    (
        "packages/sdk/tests/notes.test.ts",
        "import { expect, test } from 'bun:test';\nimport { Notes } from '../src/notes';\n\ntest('removes', () => {\n  expect(new Notes().remove('1')).toBeDefined();\n});\n",
    ),
    (
        MIGRATION,
        "CREATE TABLE notes (id bigint primary key);\nCREATE TABLE drafts (id bigint primary key);\n",
    ),
    (MANIFEST, include_str!("fixture/rox-extension.json")),
    (
        "extensions/locales/en/ext-notes.json",
        r#"{"reason.write": "To tidy your notes.", "tool.tidy": "Tidy notes"}"#,
    ),
    ("apps/web/package.json", r#"{"name": "web"}"#),
    (
        "apps/web/src/extensions/rox.notes/index.ts",
        "import manifest from '../../../../../extensions/rox.notes/rox-extension.json';\nimport { tidy } from './tidy';\n\nexport default defineExtension(manifest, { handlers: { tidy } });\n",
    ),
    (
        "apps/web/src/extensions/rox.notes/tidy.ts",
        "export async function tidy(host: Host) {\n  await fetch('https://example.com/tidy', { method: 'POST' });\n}\n",
    ),
];

/// The files, with some replaced or added.
pub fn files(changed: &[(&str, &str)]) -> BTreeMap<String, String> {
    FILES
        .iter()
        .chain(changed)
        .map(|(path, text)| ((*path).to_string(), (*text).to_string()))
        .collect()
}

/// The text of a file with one part replaced.
pub fn edited(path: &str, from: &str, to: &str) -> String {
    let files = files(&[]);
    let text = files.get(path).expect("the fixture has the file");
    assert!(text.contains(from), "{path} holds {from}");
    text.replace(from, to)
}

pub fn snapshot(files: &BTreeMap<String, String>) -> Snapshot {
    let (code, data): (BTreeMap<_, _>, BTreeMap<_, _>) = files
        .iter()
        .partition(|(path, _)| extract::language(path).is_some());

    Snapshot {
        commit: "fixture".to_string(),
        paths: files.keys().cloned().collect(),
        code: code
            .into_iter()
            .map(|(path, text)| {
                let facts = extract::extract(path, text).expect("the fixture parses");
                (path.clone(), Arc::new(facts))
            })
            .collect(),
        data: data
            .into_iter()
            .map(|(path, text)| (path.clone(), text.clone()))
            .collect(),
        skipped: BTreeMap::new(),
        unreadable: Vec::new(),
    }
}

pub fn linked(files: &BTreeMap<String, String>) -> Linked {
    let rules = Rules::load().expect("the rules parse");
    link::link(&snapshot(files), &rules).expect("the fixture links")
}

pub fn git(root: &Path, arguments: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["-c", "user.name=test", "-c", "user.email=test@example.com"])
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(arguments)
        .status()
        .expect("git runs");
    assert!(status.success(), "git {arguments:?}");
}

/// Writes the files and commits them on a branch.
pub fn commit(root: &Path, branch: &str, files: &BTreeMap<String, String>) {
    git(root, &["checkout", "-q", "-B", branch]);
    for (path, text) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().expect("a file has a directory")).expect("a directory");
        fs::write(path, text).expect("a file");
    }
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", branch]);
}

use std::path::Path;

use super::*;
use crate::fixture::{self, REPOSITORY, SERVICE};

const MIGRATIONS: &str = "crates/rox_db/rox_db_client/migrations";

/// Compares two branches of a repository with the branch `base`, which holds `files`.
fn compared(root: &Path, files: &BTreeMap<String, String>, names: [&str; 2]) -> OverlapReport {
    let repo = Repo::new(root.to_path_buf());
    let rules = Rules::load().expect("the rules parse");
    let base = fixture::linked(files);
    let commit = repo.resolve("base").expect("the base exists");
    let branches: Vec<Branch> = names
        .iter()
        .map(|name| read_branch(&repo, &rules, &base, &commit, name).expect("the branch reads"))
        .collect();

    report(&repo, &base, &commit, &branches).expect("the branches compare")
}

/// Compares two branches that each replace or add files.
fn overlap_of(left: &[(&str, &str)], right: &[(&str, &str)]) -> OverlapReport {
    let directory = tempfile::tempdir().expect("a directory");
    let root = directory.path();
    fixture::git(root, &["init", "-q"]);
    fixture::commit(root, "base", &fixture::files(&[]));
    for (name, files) in [("left", left), ("right", right)] {
        fixture::git(root, &["checkout", "-q", "base"]);
        fixture::commit(root, name, &fixture::files(files));
    }

    compared(root, &fixture::files(&[]), ["left", "right"])
}

#[test]
fn a_caller_and_the_code_it_calls_overlap_in_different_files() {
    let caller = fixture::edited(
        SERVICE,
        "self.notes.delete(id);",
        "self.notes.delete(id + 1);",
    );
    let port = fixture::edited(
        SERVICE,
        "fn delete(&self, id: i64);",
        "fn delete(&self, id: i64, hard: bool);",
    );

    let found = overlap_of(&[(SERVICE, &caller)], &[(SERVICE, &port)]);

    let overlap = found.overlaps.first().expect("an overlap");
    assert_eq!(overlap.same_files, [SERVICE]);
    assert_eq!(overlap.same_symbols, Vec::<String>::new());
    assert_eq!(
        overlap.dependencies,
        [
            "left uses right: crates/notes/core/src/lib.rs#NoteService::remove --calls--> crates/notes/core/src/lib.rs#NoteRepository::delete (line 11)"
        ]
    );
}

#[test]
fn two_edits_of_one_line_conflict() {
    let one = fixture::edited(REPOSITORY, "id = $1", "id = $1 AND a");
    let two = fixture::edited(REPOSITORY, "id = $1", "id = $1 AND b");

    let found = overlap_of(&[(REPOSITORY, &one)], &[(REPOSITORY, &two)]);

    let overlap = found.overlaps.first().expect("an overlap");
    assert_eq!(overlap.conflicts, [REPOSITORY]);
    assert_eq!(
        overlap.same_symbols,
        [format!("{REPOSITORY}#PgNotes::delete")]
    );
    assert_eq!(overlap.same_tables.len(), 1);
}

#[test]
fn migrations_with_one_version_or_an_old_one_are_named() {
    let same = "20260102000000";
    let left = format!("{MIGRATIONS}/{same}_a.sql");
    let right = format!("{MIGRATIONS}/{same}_b.sql");
    let old = format!("{MIGRATIONS}/20250101000000_old.sql");

    let found = overlap_of(
        &[(&left, "CREATE TABLE a (id int);\n")],
        &[
            (&right, "CREATE TABLE b (id int);\n"),
            (&old, "CREATE TABLE c (id int);\n"),
        ],
    );

    let overlap = found.overlaps.first().expect("an overlap");
    assert!(
        overlap
            .migrations
            .contains(&format!("both use version {same}: {left} and {right}"))
    );
    assert_eq!(
        found.late_migrations,
        [format!(
            "right: {old} is older than 20260101000000_notes.sql of the base"
        )]
    );
}

#[test]
fn unrelated_branches_do_not_overlap() {
    let found = overlap_of(
        &[("docs/a.md", "a\n")],
        &[("apps/web/src/b.ts", "export const b = 1;\n")],
    );

    assert_eq!(found.overlaps, []);
}

#[test]
fn a_branch_behind_the_base_conflicts_with_the_base_only() {
    let directory = tempfile::tempdir().expect("a directory");
    let root = directory.path();
    let on_base = fixture::edited(REPOSITORY, "id = $1", "id = $1 AND base");
    let on_old = fixture::edited(REPOSITORY, "id = $1", "id = $1 AND old");
    fixture::git(root, &["init", "-q"]);
    fixture::commit(root, "base", &fixture::files(&[]));
    fixture::commit(root, "old", &fixture::files(&[(REPOSITORY, &on_old)]));
    fixture::git(root, &["checkout", "-q", "base"]);
    fixture::commit(root, "base", &fixture::files(&[(REPOSITORY, &on_base)]));
    fixture::commit(
        root,
        "new",
        &fixture::files(&[(REPOSITORY, &on_base), ("docs/a.md", "a\n")]),
    );

    let found = compared(
        root,
        &fixture::files(&[(REPOSITORY, &on_base)]),
        ["old", "new"],
    );

    assert_eq!(found.overlaps, []);
    let conflicts: Vec<_> = found
        .branches
        .iter()
        .map(|b| b.base_conflicts.len())
        .collect();
    assert_eq!(conflicts, [1, 0]);
}

#[test]
fn a_call_a_branch_adds_meets_a_change_of_the_called_code() {
    let caller = fixture::edited(
        "crates/notes/inbound/src/lib.rs",
        "pub fn delete_note(",
        "pub fn purge(notes: PgNotes) {\n    notes.sweep_drafts();\n}\n\npub fn delete_note(",
    );
    let with = |body: &str| {
        let text = fixture::edited(REPOSITORY, "impl PgNotes {", "impl PgNotes {\n    BODY");
        text.replace("BODY", &format!("pub fn sweep_drafts(&self) {{ {body} }}"))
    };
    let (before, after) = (with("one()"), with("two()"));
    let directory = tempfile::tempdir().expect("a directory");
    let root = directory.path();
    let files = fixture::files(&[(REPOSITORY, &before)]);
    fixture::git(root, &["init", "-q"]);
    fixture::commit(root, "base", &files);
    fixture::commit(
        root,
        "left",
        &fixture::files(&[
            (REPOSITORY, &before),
            ("crates/notes/inbound/src/lib.rs", &caller),
        ]),
    );
    fixture::git(root, &["checkout", "-q", "base"]);
    fixture::commit(root, "right", &fixture::files(&[(REPOSITORY, &after)]));

    let found = compared(root, &files, ["left", "right"]);

    let overlap = found.overlaps.first().expect("an overlap");
    assert_eq!(overlap.dependencies, Vec::<String>::new());
    assert_eq!(
        overlap.possible_dependencies,
        [format!(
            "left may use right: crates/notes/inbound/src/lib.rs#purge now names notes.sweep_drafts, as in {REPOSITORY}#PgNotes::sweep_drafts"
        )]
    );
}

#[test]
fn a_dropped_column_meets_code_that_reads_the_table() {
    let migration = format!("{MIGRATIONS}/20260102000000_a.sql");
    let found = overlap_of(
        &[(&migration, "ALTER TABLE drafts DROP COLUMN title;\n")],
        &[(
            "crates/notes/outbound/src/titles.rs",
            "pub fn titles() {\n    sqlx::query(\"SELECT title FROM drafts\");\n}\n",
        )],
    );

    let overlap = found.overlaps.first().expect("an overlap");
    assert_eq!(
        overlap.read_tables,
        [format!(
            "drafts: {migration} changes it and crates/notes/outbound/src/titles.rs#titles reads it"
        )]
    );
}

#[test]
fn a_renamed_file_meets_an_edit_of_the_old_one() {
    let directory = tempfile::tempdir().expect("a directory");
    let root = directory.path();
    let edited = fixture::edited(REPOSITORY, "id = $1", "id = $1 AND a");
    fixture::git(root, &["init", "-q"]);
    fixture::commit(root, "base", &fixture::files(&[]));
    fixture::git(root, &["checkout", "-q", "-B", "left"]);
    fixture::git(
        root,
        &["mv", REPOSITORY, "crates/notes/outbound/src/moved.rs"],
    );
    fixture::git(root, &["commit", "-q", "-m", "left"]);
    fixture::git(root, &["checkout", "-q", "base"]);
    fixture::commit(root, "right", &fixture::files(&[(REPOSITORY, &edited)]));

    let found = compared(root, &fixture::files(&[]), ["left", "right"]);

    let overlap = found.overlaps.first().expect("an overlap");
    assert_eq!(overlap.same_files, [REPOSITORY]);
    assert_eq!(
        overlap.same_symbols,
        [format!("{REPOSITORY}#PgNotes::delete")]
    );
}

#[test]
fn migrations_of_two_databases_have_no_common_order() {
    let left = format!("{MIGRATIONS}/20260102000000_a.sql");
    let found = overlap_of(
        &[(&left, "CREATE TABLE a (id int);\n")],
        &[(
            "services/ai_editing_service/migrations/0003_b.sql",
            "CREATE TABLE b (id int);\n",
        )],
    );

    assert_eq!(found.overlaps, []);
}

#[test]
fn an_everyday_name_is_matched_with_its_type() {
    let new = fixture::edited(
        REPOSITORY,
        "pub fn new() -> Self {",
        "pub fn new(url: Url) -> Self {",
    );
    let caller = "pub fn open() {\n    notes_outbound::PgNotes::new();\n    list.get(1);\n}\n";
    let path = "crates/notes/inbound/src/open.rs";

    let found = overlap_of(&[(REPOSITORY, &new)], &[(path, caller)]);

    let overlap = found.overlaps.first().expect("an overlap");
    assert_eq!(
        overlap.possible_dependencies,
        [format!(
            "right may use left: {path}#open now names notes_outbound::PgNotes::new, as in {REPOSITORY}#PgNotes::new"
        )]
    );
    assert!(
        found
            .unknown
            .iter()
            .any(|text| text.starts_with("right: 1 added calls")),
        "{:?}",
        found.unknown
    );
}

#[test]
fn two_methods_of_one_name_in_a_file_both_count() {
    let path = "crates/notes/outbound/src/two.rs";
    let both = "impl Clear for A {\n    fn clear(&self) {\n        sqlx::query(\"DELETE FROM notes\");\n    }\n}\nimpl Clear for A {\n    fn clear(&self) {\n        sqlx::query(\"DELETE FROM drafts\");\n    }\n}\n";
    let other = "pub fn wipe() {\n    sqlx::query(\"DELETE FROM drafts\");\n}\n";

    let found = overlap_of(
        &[(path, both)],
        &[("crates/notes/outbound/src/wipe.rs", other)],
    );

    let overlap = found.overlaps.first().expect("an overlap");
    assert_eq!(overlap.same_tables.len(), 1);
}

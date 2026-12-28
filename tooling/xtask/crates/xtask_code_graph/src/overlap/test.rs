use super::*;
use crate::fixture::{self, REPOSITORY, SERVICE};

const MIGRATIONS: &str = "crates/rox_db/rox_db_client/migrations";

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

    let repo = Repo::new(root.to_path_buf());
    let rules = Rules::load().expect("the rules parse");
    let base = fixture::linked(&fixture::files(&[]));
    let commit = repo.resolve("base").expect("the base exists");
    let branches: Vec<Branch> = ["left", "right"]
        .iter()
        .map(|name| read_branch(&repo, &rules, &base, &commit, name).expect("the branch reads"))
        .collect();

    report(&repo, &base, &commit, &branches).expect("the branches compare")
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

    let repo = Repo::new(root.to_path_buf());
    let rules = Rules::load().expect("the rules parse");
    let base = fixture::linked(&fixture::files(&[(REPOSITORY, &on_base)]));
    let commit = repo.resolve("base").expect("the base exists");
    let branches: Vec<Branch> = ["old", "new"]
        .iter()
        .map(|name| read_branch(&repo, &rules, &base, &commit, name).expect("the branch reads"))
        .collect();
    let found = report(&repo, &base, &commit, &branches).expect("the branches compare");

    assert_eq!(found.overlaps, []);
    let conflicts: Vec<_> = found
        .branches
        .iter()
        .map(|b| b.base_conflicts.len())
        .collect();
    assert_eq!(conflicts, [1, 0]);
}

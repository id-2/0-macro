use super::*;
use crate::fixture::{self, REPOSITORY, SERVICE};

/// The impact of replacing one part of one file.
fn impact_of(path: &str, from: &str, to: &str) -> Impact {
    let text = fixture::edited(path, from, to);
    let base = fixture::linked(&fixture::files(&[]));
    let head = fixture::linked(&fixture::files(&[(path, &text)]));
    let original = fixture::files(&[]);
    let line = original
        .get(path)
        .and_then(|text| text.lines().position(|line| line.contains(from)))
        .expect("the line exists") as u32
        + 1;
    let change = FileChange {
        old_path: Some(path.to_string()),
        new_path: Some(path.to_string()),
        old_lines: vec![(line, line)],
        new_lines: vec![(line, line)],
    };

    impact(
        &Revision {
            commit: "base",
            linked: &base,
        },
        &Revision {
            commit: "head",
            linked: &head,
        },
        &[change],
    )
}

fn packages(found: &Impact) -> Vec<(&str, &str)> {
    found
        .tests
        .run
        .iter()
        .map(|p| (p.package.as_str(), p.command.as_str()))
        .collect()
}

#[test]
fn an_adapter_change_runs_tests_that_compile_it() {
    let found = impact_of(REPOSITORY, "WHERE id = $1", "WHERE id = $1 AND true");

    // `notes_core` tests a fake of the adapter, so they are left out.
    assert_eq!(
        packages(&found),
        [
            (
                "notes_inbound",
                "just rust-test -p notes_inbound -- --exact test::refuses_a_stranger"
            ),
            (
                "notes_outbound",
                "just rust-test -p notes_outbound -- --exact test::deletes_a_note"
            ),
        ]
    );
    assert_eq!(
        found.tests.remote,
        [crate::testing::PackageCount {
            package: "packages/sdk".to_string(),
            tests: 1
        }]
    );
    assert_eq!(found.new_effects, []);
}

#[test]
fn a_service_change_runs_its_own_tests_and_those_above_it() {
    let found = impact_of(
        SERVICE,
        "self.notes.delete(id);",
        "self.notes.delete(id + 1);",
    );

    let names: Vec<_> = packages(&found).into_iter().map(|(name, _)| name).collect();
    assert_eq!(names, ["notes_core", "notes_inbound"]);
    assert!(found.reachable_effects.contains_key("deletes"));
}

#[test]
fn a_new_effect_is_told_from_one_that_was_there() {
    let found = impact_of(
        REPOSITORY,
        "DELETE FROM notes WHERE id = $1",
        "DELETE FROM notes, drafts WHERE id = $1",
    );
    assert_eq!(found.new_effects, []);

    let found = impact_of(REPOSITORY, "DELETE FROM notes", "DELETE FROM drafts");
    let what = |effects: &[EffectChange]| -> Vec<(String, String)> {
        effects
            .iter()
            .map(|e| (e.effect.clone(), e.what.clone()))
            .collect()
    };
    assert_eq!(
        what(&found.new_effects),
        [("deletes".to_string(), "rows of drafts".to_string())]
    );
    assert_eq!(
        what(&found.removed_effects),
        [("deletes".to_string(), "rows of notes".to_string())]
    );
}

#[test]
fn a_file_no_reader_knows_is_named_and_not_passed_over() {
    let linked = fixture::linked(&fixture::files(&[]));
    let revision = Revision {
        commit: "same",
        linked: &linked,
    };
    let change = FileChange {
        old_path: Some("crates/notes/core/src/words.bin".to_string()),
        new_path: Some("crates/notes/core/src/words.bin".to_string()),
        ..FileChange::default()
    };

    let found = impact(&revision, &revision, &[change]);

    assert_eq!(found.unknown.unmodelled_files.len(), 1);
    let whole: Vec<_> = found
        .tests
        .whole
        .iter()
        .map(|p| p.command.as_str())
        .collect();
    assert_eq!(whole, ["just rust-test -p notes_core"]);
}

#[test]
fn recall_does_not_count_a_test_for_editing_itself() {
    let linked = fixture::linked(&fixture::files(&[]));
    let revision = Revision {
        commit: "same",
        linked: &linked,
    };
    let edit = |path: &str, line: u32| FileChange {
        old_path: Some(path.to_string()),
        new_path: Some(path.to_string()),
        old_lines: vec![(line, line)],
        new_lines: vec![(line, line)],
    };
    let test = edit("crates/notes/outbound/src/test.rs", 5);

    let alone = recall(&revision, &revision, std::slice::from_ref(&test));
    assert_eq!((alone.found.len(), alone.missed.len()), (0, 1));

    let together = recall(&revision, &revision, &[test, edit(REPOSITORY, 13)]);
    assert_eq!((together.found.len(), together.missed.len()), (1, 0));
}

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

/// The impact of two sets of files with the change between them given.
fn impact_between(old: &[(&str, &str)], new: &[(&str, &str)], changes: &[FileChange]) -> Impact {
    let base = fixture::linked(&fixture::files(old));
    let head = fixture::linked(&fixture::files(new));
    impact(
        &Revision {
            commit: "base",
            linked: &base,
        },
        &Revision {
            commit: "head",
            linked: &head,
        },
        changes,
    )
}

fn change(path: &str, old_lines: &[(u32, u32)], new_lines: &[(u32, u32)]) -> FileChange {
    FileChange {
        old_path: Some(path.to_string()),
        new_path: Some(path.to_string()),
        old_lines: old_lines.to_vec(),
        new_lines: new_lines.to_vec(),
    }
}

#[test]
fn a_change_that_only_deletes_lines_reaches_its_tests() {
    let shorter = fixture::edited(SERVICE, "        self.notes.delete(id);\n", "");
    let edit = change(SERVICE, &[(11, 11)], &[]);

    let found = impact_between(&[], &[(SERVICE, &shorter)], std::slice::from_ref(&edit));

    let names: Vec<_> = packages(&found).into_iter().map(|(name, _)| name).collect();
    assert_eq!(names, ["notes_core", "notes_inbound"]);

    // An import that is gone is still a change outside every item.
    let import = change("crates/notes/inbound/src/lib.rs", &[(1, 1)], &[]);
    let found = impact_between(&[], &[], &[import]);
    assert_eq!(found.unknown.loose_files.len(), 1);
}

#[test]
fn a_test_in_a_program_of_a_package_is_named_as_the_runner_does() {
    let program = "pub fn fold() {}\n\n#[cfg(test)]\nmod test;\n\nfn main() {}\n";
    let test = "use super::*;\n\n#[test]\nfn folds() {\n    fold();\n}\n";
    let files = [
        ("crates/notes/core/src/bin/fold/main.rs", program),
        ("crates/notes/core/src/bin/fold/test.rs", test),
    ];

    let edit = change(files[0].0, &[(1, 1)], &[(1, 1)]);
    let found = impact_between(&files, &files, &[edit]);

    assert_eq!(
        packages(&found),
        [(
            "notes_core",
            "just rust-test -p notes_core -- --exact test::folds"
        )]
    );
}

#[test]
fn a_test_in_a_program_the_manifest_names_has_no_directory_in_its_name() {
    let manifest = "[package]\nname = \"notes_core\"\n\n[[test]]\nname = \"flow\"\npath = \"tests/notes/flow.rs\"\n\n[[test]]\nname = \"http\"\npath = \"tests/notes/http/main.rs\"\n";
    let test = "#[test]\nfn NAME() {\n    notes_core::shown();\n}\n";
    let shown = "pub fn shown() {}\n";
    let (flow, main, part) = (
        test.replace("NAME", "flows"),
        test.replace("NAME", "serves"),
        test.replace("NAME", "answers"),
    );
    let files = [
        ("crates/notes/core/Cargo.toml", manifest),
        (SERVICE, shown),
        ("crates/notes/core/tests/notes/flow.rs", flow.as_str()),
        ("crates/notes/core/tests/notes/http/main.rs", main.as_str()),
        ("crates/notes/core/tests/notes/http/part.rs", part.as_str()),
    ];

    let edit = change(SERVICE, &[(1, 1)], &[(1, 1)]);
    let found = impact_between(&files, &files, &[edit]);

    assert_eq!(
        packages(&found),
        [(
            "notes_core",
            "just rust-test -p notes_core -- --exact flows part::answers serves"
        )]
    );
}

#[test]
fn a_file_no_package_covers_is_named() {
    let edits = [
        change("Cargo.toml", &[(1, 1)], &[(1, 1)]),
        change("vendor/sqlx-core/src/lib.rs", &[(1, 1)], &[(1, 1)]),
        change("packages/sdk/src/generated/client.ts", &[(1, 1)], &[(1, 1)]),
    ];

    let found = impact_between(&[], &[], &edits);

    assert_eq!(
        Vec::from_iter(found.tests.uncovered),
        [
            "a package manifest changed: Cargo.toml",
            "code the graph does not read changed: vendor/sqlx-core/src/lib.rs",
            "generated code changed: packages/sdk/src/generated/client.ts",
        ]
    );
    assert_eq!(found.tests.whole, []);
}

#[test]
fn a_test_with_a_local_path_is_run_although_a_request_is_shorter() {
    let helper = "export function shown(): string {\n  return 'a';\n}\n";
    let middle = "import { shown } from './shown';\n\nexport function list(): string {\n  return shown();\n}\n";
    let view =
        "import { list } from './list';\n\nexport function view(): string {\n  return list();\n}\n";
    let test = "import { expect, test } from 'bun:test';\nimport { Notes } from '../src/notes';\nimport { view } from '../src/view';\n\ntest('shows', () => {\n  new Notes().remove('1');\n  expect(view()).toBe('a');\n});\n";
    let files = [
        ("packages/sdk/src/shown.ts", helper),
        ("packages/sdk/src/list.ts", middle),
        ("packages/sdk/src/view.ts", view),
        ("packages/sdk/tests/view.test.ts", test),
    ];
    let edits = [
        change(files[0].0, &[(2, 2)], &[(2, 2)]),
        change("crates/notes/inbound/src/lib.rs", &[(11, 11)], &[(11, 11)]),
    ];

    let found = impact_between(&files, &files, &edits);

    let sdk: Vec<_> = packages(&found)
        .into_iter()
        .filter(|(name, _)| *name == "packages/sdk")
        .collect();
    assert_eq!(
        sdk,
        [(
            "packages/sdk",
            "(\\cd packages/sdk && bun test tests/view.test.ts)"
        )]
    );
}

#[test]
fn a_method_with_an_everyday_name_is_an_unknown_area() {
    let found = impact_of(
        SERVICE,
        "self.notes.delete(id);",
        "self.notes.delete(id + 1);",
    );

    assert_eq!(
        Vec::from_iter(found.unknown.common_names),
        [format!("{SERVICE}#NoteService::remove")]
    );
}

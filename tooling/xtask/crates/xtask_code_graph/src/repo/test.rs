use super::*;

#[test]
fn a_removed_line_that_looks_like_a_header_is_not_one() {
    let diff = "diff --git a/x.sql b/x.sql\n--- a/x.sql\n+++ b/x.sql\n@@ -3 +3,2 @@\n--- a comment\n+++ b\n+one\n";

    assert_eq!(
        parse_diff(diff),
        [FileChange {
            old_path: Some("x.sql".to_string()),
            new_path: Some("x.sql".to_string()),
            old_lines: vec![(3, 3)],
            new_lines: vec![(3, 4)],
        }]
    );
}

#[test]
fn renamed_added_and_deleted_files_keep_the_right_sides() {
    let diff = "diff --git a/old.rs b/new.rs\nsimilarity index 100%\nrename from old.rs\nrename to new.rs\ndiff --git a/added.rs b/added.rs\nnew file mode 100644\n--- /dev/null\n+++ b/added.rs\n@@ -0,0 +1,2 @@\n+a\n+b\ndiff --git a/gone.png b/gone.png\ndeleted file mode 100644\n";
    let paths: Vec<_> = parse_diff(diff)
        .into_iter()
        .map(|change| (change.old_path, change.new_path, change.new_lines))
        .collect();

    assert_eq!(
        paths,
        [
            (
                Some("old.rs".to_string()),
                Some("new.rs".to_string()),
                vec![]
            ),
            (None, Some("added.rs".to_string()), vec![(1, 2)]),
            (Some("gone.png".to_string()), None, vec![]),
        ]
    );
}

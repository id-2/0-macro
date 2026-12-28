use super::*;

fn uses(sql: &str) -> Vec<(String, TableAction)> {
    table_uses(sql, 1)
        .into_iter()
        .map(|used| (used.table, used.action))
        .collect()
}

#[test]
fn each_statement_names_its_tables() {
    assert_eq!(
        uses("INSERT INTO a SELECT * FROM b JOIN public.c ON true"),
        [
            ("a".to_string(), TableAction::Writes),
            ("b".to_string(), TableAction::Reads),
            ("c".to_string(), TableAction::Reads),
        ]
    );
}

#[test]
fn a_common_table_expression_is_not_a_table() {
    assert_eq!(
        uses("WITH gone AS (DELETE FROM a RETURNING id) SELECT id FROM gone"),
        [("a".to_string(), TableAction::Deletes)]
    );
}

#[test]
fn marking_rows_as_deleted_is_told_from_writing_and_deleting() {
    assert_eq!(
        uses("UPDATE a SET deleted_at = now() WHERE id = 1"),
        [("a".to_string(), TableAction::SoftDeletes)]
    );
}

#[test]
fn comments_and_strings_hold_no_tables() {
    assert_eq!(
        uses("-- DELETE FROM a\nSELECT 'DROP TABLE b' FROM c"),
        [("c".to_string(), TableAction::Reads)]
    );
}

#[test]
fn prose_is_not_sql() {
    assert!(!looks_like_sql("Select a file from the list"));
    assert!(!looks_like_sql("truncate text-sm"));
    assert!(looks_like_sql("select id from files"));
}

#[test]
fn made_and_renamed_tables_are_known() {
    let made = created_tables(
        "CREATE TABLE IF NOT EXISTS a (id int); CREATE OR REPLACE VIEW b AS SELECT 1; ALTER TABLE a RENAME TO c; ALTER TABLE c RENAME COLUMN x TO y;",
    );

    assert_eq!(made.into_iter().collect::<Vec<_>>(), ["a", "b", "c"]);
}

#[test]
fn a_view_is_made_and_dropped_like_a_table() {
    assert_eq!(
        uses("DROP MATERIALIZED VIEW a; CREATE OR REPLACE VIEW b AS SELECT id FROM c"),
        [
            ("a".to_string(), TableAction::DropsTable),
            ("b".to_string(), TableAction::CreatesTable),
            ("c".to_string(), TableAction::Reads),
        ]
    );
}

#[test]
fn a_function_in_a_lateral_join_is_no_table() {
    assert_eq!(
        uses("SELECT 1 FROM a CROSS JOIN LATERAL jsonb_array_elements(a.items) AS item"),
        [("a".to_string(), TableAction::Reads)]
    );
}

#[test]
fn a_computed_part_is_never_a_table() {
    let computed = format!("SELECT id FROM {COMPUTED} ORDER BY id");
    assert_eq!(uses(&computed), []);
    assert!(has_computed_table(&computed));

    for name in [format!("\"{COMPUTED}\""), format!("main.{COMPUTED}")] {
        assert!(has_computed_table(&format!("DELETE FROM {name}")), "{name}");
    }

    let value = format!("DELETE FROM a WHERE id = {COMPUTED}");
    assert_eq!(uses(&value), [("a".to_string(), TableAction::Deletes)]);
    assert!(!has_computed_table(&value));
}

use super::*;
use crate::fixture::{self, REPOSITORY, SERVICE};
use crate::walk::{self, Direction};

fn explain(linked: &Linked, from: &str, to: &str) -> Vec<String> {
    let graph = &linked.graph;
    let start = graph.find(from).unwrap_or_else(|| panic!("no node {from}"));
    let end = graph.find(to).unwrap_or_else(|| panic!("no node {to}"));

    walk::reach(graph, [start], Direction::Dependencies, walk::is_code).explain(end)
}

#[test]
fn an_sdk_method_leads_to_the_table_it_deletes_from() {
    let linked = fixture::linked(&fixture::files(&[]));

    assert_eq!(
        explain(
            &linked,
            "packages/sdk/src/notes.ts#Notes.remove",
            "effect:deletes:rows of notes"
        ),
        [
            "packages/sdk/src/notes.ts#Notes.remove --requests--> route:storage DELETE /notes/{id} (line 3)",
            "route:storage DELETE /notes/{id} --serves--> crates/notes/inbound/src/lib.rs#delete_note (crates/notes/inbound/src/lib.rs:9, declared)",
            "crates/notes/inbound/src/lib.rs#delete_note --calls--> crates/notes/core/src/lib.rs#NoteService::remove (line 11)",
            "crates/notes/core/src/lib.rs#NoteService::remove --calls--> crates/notes/core/src/lib.rs#NoteRepository::delete (line 11)",
            "crates/notes/core/src/lib.rs#NoteRepository::delete --dispatches--> crates/notes/outbound/src/lib.rs#PgNotes::delete (crates/notes/outbound/src/lib.rs:12)",
            "crates/notes/outbound/src/lib.rs#PgNotes::delete --has_effect--> effect:deletes:rows of notes (line 13)",
        ]
    );
}

#[test]
fn a_table_leads_to_its_migration() {
    let linked = fixture::linked(&fixture::files(&[]));

    let migration = format!("migration:{}", fixture::MIGRATION);
    assert!(!explain(&linked, "table:notes", &migration).is_empty());
}

#[test]
fn a_name_that_leads_nowhere_is_a_gap_with_its_line() {
    let text = fixture::edited(
        SERVICE,
        "self.notes.delete(id);",
        "crate::missing::run(id);",
    );
    let linked = fixture::linked(&fixture::files(&[(SERVICE, &text)]));

    let gaps: Vec<_> = linked
        .gaps
        .iter()
        .map(|gap| (gap.kind, gap.text.as_str(), gap.line))
        .collect();
    assert_eq!(gaps, [(GapKind::UnresolvedName, "crate::missing::run", 11)]);
}

#[test]
fn sql_built_at_run_time_is_a_gap() {
    let text = fixture::edited(
        REPOSITORY,
        "sqlx::query!(\"DELETE FROM notes WHERE id = $1\", id);",
        "let sql = build(id);\n        sqlx::query(&sql);",
    );
    let linked = fixture::linked(&fixture::files(&[(REPOSITORY, &text)]));

    assert!(
        linked
            .gaps
            .iter()
            .any(|gap| gap.kind == GapKind::DynamicSql)
    );
}

#[test]
fn a_handler_nobody_wrote_is_a_gap() {
    let linked = fixture::linked(&fixture::files(&[(
        "apps/web/src/extensions/rox.notes/index.ts",
        "export default defineExtension(manifest, { handlers: {} });\n",
    )]));

    assert!(
        linked
            .gaps
            .iter()
            .any(|gap| gap.kind == GapKind::MissingHandler && gap.text == "tidy")
    );
}

#[test]
fn a_table_nothing_creates_is_a_gap_and_no_effect() {
    let text = fixture::edited(REPOSITORY, "DELETE FROM notes", "DELETE FROM the");
    let linked = fixture::linked(&fixture::files(&[(REPOSITORY, &text)]));

    assert!(linked.graph.find("table:the").is_none());
    assert!(linked.graph.find("effect:deletes:rows of the").is_none());
    assert!(
        linked
            .gaps
            .iter()
            .any(|gap| gap.kind == GapKind::UnknownTable && gap.text == "the")
    );
}

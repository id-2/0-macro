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

#[test]
fn a_field_and_a_base_class_say_what_a_typescript_call_runs() {
    let linked = fixture::linked(&fixture::files(&[
        (
            "packages/sdk/src/notes.ts",
            "class Entity {\n  protected async mutate(run: Run) {}\n}\nexport class Notes extends Entity {\n  remove(id: string) {\n    return this.mutate((c) => c.storage.deleteNote({ path: { id } }));\n  }\n}\n",
        ),
        (
            "packages/sdk/src/folder.ts",
            "import { Notes } from './notes';\n\nexport class Folder {\n  constructor(readonly notes: Notes) {}\n}\n\nexport class Shelf {\n  constructor(private readonly folder: Folder) {}\n\n  clear() {\n    return this.folder.notes.remove('1');\n  }\n}\n\nexport function empty(folder: Folder | undefined) {\n  return folder?.notes.remove('1');\n}\n",
        ),
    ]));

    let remove = "packages/sdk/src/notes.ts#Notes.remove";
    assert_eq!(
        explain(&linked, remove, "packages/sdk/src/notes.ts#Entity.mutate").len(),
        1
    );
    assert_eq!(
        explain(&linked, remove, "route:storage DELETE /notes/{id}"),
        [
            "packages/sdk/src/notes.ts#Notes.remove --requests--> route:storage DELETE /notes/{id} (line 6, inferred)"
        ]
    );
    for caller in ["Shelf.clear", "empty"] {
        let caller = format!("packages/sdk/src/folder.ts#{caller}");
        assert_eq!(explain(&linked, &caller, remove).len(), 1, "{caller}");
    }
}

#[test]
fn an_outside_name_seen_through_the_parent_module_is_no_gap() {
    let service = fixture::edited(SERVICE, "self.notes.delete(id);", "Uuid::now_v7();");
    let service = format!("use uuid::Uuid;\n{service}");
    let test = "use super::*;\n\nfn id() -> Uuid {\n    Uuid::now_v7()\n}\n";
    let manifest = "[package]\nname = \"notes_core\"\n[dependencies]\nuuid = \"1\"\n";
    let linked = fixture::linked(&fixture::files(&[
        (SERVICE, &service),
        ("crates/notes/core/src/test.rs", test),
        ("crates/notes/core/Cargo.toml", manifest),
    ]));

    let gaps: Vec<_> = linked.gaps.iter().map(|gap| gap.text.as_str()).collect();
    assert!(!gaps.contains(&"Uuid::now_v7"), "{gaps:?}");
}

#[test]
fn sql_in_a_typescript_template_names_its_tables() {
    let path = "services/files/src/index.ts";
    let text = "export async function clear(id: string) {\n  await sql`DELETE FROM drafts\n    WHERE id = ${id}`;\n  await db.query(`SELECT id FROM ${table}`);\n}\n";
    let linked = fixture::linked(&fixture::files(&[(path, text)]));
    let graph = &linked.graph;
    let node = graph.find(&format!("{path}#clear")).expect("the function");

    let touched: Vec<_> = graph
        .outgoing(node)
        .filter_map(|e| graph.nodes.get(e.to))
        .map(|n| n.id.as_str())
        .collect();
    assert!(touched.contains(&"table:drafts"), "{touched:?}");
    assert!(
        touched.iter().any(|id| id.starts_with("effect:deletes")),
        "{touched:?}"
    );
    let gaps: Vec<_> = linked
        .gaps
        .iter()
        .filter(|g| g.node == node && g.kind == GapKind::DynamicSql)
        .map(|g| g.line)
        .collect();
    assert_eq!(gaps, [4]);
}

#[test]
fn a_request_with_a_query_string_sends_data() {
    let path = "crates/notes/outbound/src/calendar.rs";
    let text = "pub async fn remove(client: &Client) {\n    client.delete(URL).bearer_auth(token()).query(&[(\"a\", \"b\")]).send().await;\n}\n";
    let linked = fixture::linked(&fixture::files(&[(path, text)]));
    let graph = &linked.graph;
    let node = graph.find(&format!("{path}#remove")).expect("the function");

    assert!(
        graph
            .outgoing(node)
            .filter_map(|e| graph.nodes.get(e.to))
            .any(|n| n.id.starts_with("effect:sends_data"))
    );
}

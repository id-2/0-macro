use super::*;
use serde_json::json;

struct FakePostgresHost {
    can_read: bool,
    snapshot: Option<PostgresSnapshot>,
}

impl PostgresViewerHost for FakePostgresHost {
    fn has_permission(&self, capability: &str) -> bool {
        self.can_read && capability == "documents.read"
    }

    fn read_snapshot(&self, document_id: &str) -> Result<Option<PostgresSnapshot>, PackageError> {
        Ok(self
            .snapshot
            .clone()
            .filter(|s| s.document_id == document_id))
    }
}

const SAMPLE_DUMP: &str = r#"-- PostgreSQL database dump
-- Dumped from database version 16.4
CREATE TABLE public.accounts (
  id bigint PRIMARY KEY,
  email varchar(255) NOT NULL,
  balance numeric(12,2) DEFAULT 0
);"#;

#[test]
fn detects_pgdmp_and_parses_plain_sql_create_table_schema() {
    assert!(has_pgdump_magic(b"PGDMP\x01\x0e"));
    assert!(!has_pgdump_magic(b"SELECT 1"));

    let snap = parse_plain_sql_dump("dump-1", "backup.sql", SAMPLE_DUMP);
    assert_eq!(snap.dump_format, "plain-sql");
    assert_eq!(snap.pg_version.as_deref(), Some("16.4"));
    assert_eq!(snap.tables.len(), 1);
    let tbl = &snap.tables[0];
    assert_eq!(tbl.schema_name, "public");
    assert_eq!(tbl.name, "accounts");
    assert!(tbl.columns[0].primary_key);
    assert!(!tbl.columns[1].nullable);
    assert_eq!(tbl.columns[2].default_value.as_deref(), Some("0"));
}

#[test]
fn rejects_pg_dangerous_sql_meta_commands_and_dollar_quotes() {
    assert!(validate_read_only_sql("SELECT id, email FROM public.accounts LIMIT 10").is_ok());

    for bad in [
        "COPY accounts TO '/tmp/out.csv'",
        "\\copy accounts TO /tmp/out.csv",
        "DO $$ BEGIN PERFORM 1; END $$",
        "SELECT pg_read_file('/etc/passwd')",
        "SELECT \"pg_execute_server_program\"('id')",
        "SELECT lo_export(1, '/tmp/x')",
        "GRANT ALL ON accounts TO public",
        "REVOKE ALL ON accounts FROM public",
        "DROP TABLE public.accounts",
        "SELECT 1; DELETE FROM accounts",
        "SELECT 1 -- comment",
        "SELECT /* x */ 1",
    ] {
        assert_eq!(
            validate_read_only_sql(bad).unwrap_err().code,
            "readonly_violation",
            "sql={bad}"
        );
    }

    let csv = format_rows_as_csv(&["email".to_owned()], &[vec![json!("=CMD()")]]);
    assert!(csv.contains("\"'=CMD()\""));
}

#[test]
fn evaluates_select_and_handles_unconfigured_and_permission_denied() {
    let mut snap = parse_plain_sql_dump("dump-1", "backup.sql", SAMPLE_DUMP);
    snap.rows_by_table.insert(
        "accounts".to_owned(),
        vec![
            vec![json!(1), json!("a@example.com"), json!(100)],
            vec![json!(2), json!("b@example.com"), json!(250)],
        ],
    );
    let host = FakePostgresHost {
        can_read: true,
        snapshot: Some(snap),
    };
    let out = PostgresViewer::tool_run_select(
        &host,
        &json!({
            "documentId": "dump-1",
            "sql": "SELECT email FROM public.accounts WHERE id = 2"
        }),
    )
    .expect("select");
    assert_eq!(out["columns"], json!(["email"]));
    assert_eq!(out["rows"], json!([["b@example.com"]]));

    let empty = FakePostgresHost {
        can_read: true,
        snapshot: None,
    };
    assert_eq!(
        PostgresViewer::tool_list_tables(&empty, &json!({ "documentId": "none" }))
            .unwrap()["status"],
        "unconfigured"
    );

    let denied = FakePostgresHost {
        can_read: false,
        snapshot: None,
    };
    assert_eq!(
        PostgresViewer::tool_list_tables(&denied, &json!({ "documentId": "dump-1" }))
            .unwrap_err()
            .code,
        "permission_denied"
    );
}

use super::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;

struct FakeSqliteHost {
    can_read: bool,
    snapshot: Option<SqliteSnapshot>,
}

impl SqliteViewerHost for FakeSqliteHost {
    fn has_permission(&self, capability: &str) -> bool {
        self.can_read && capability == "documents.read"
    }

    fn read_snapshot(&self, document_id: &str) -> Result<Option<SqliteSnapshot>, PackageError> {
        Ok(self
            .snapshot
            .clone()
            .filter(|s| s.document_id == document_id))
    }
}

fn sample_snapshot() -> SqliteSnapshot {
    let mut rows_by_table = BTreeMap::new();
    rows_by_table.insert(
        "users".to_owned(),
        vec![
            vec![json!(1), json!("Alice")],
            vec![json!(2), json!("=SUM(A1:A2)")],
        ],
    );
    SqliteSnapshot {
        document_id: "db-1".to_owned(),
        filename: "app.sqlite".to_owned(),
        byte_size: Some(8192),
        page_size: Some(4096),
        encoding: Some("UTF-8".to_owned()),
        schema_version: Some(4),
        tables: vec![TableSchema {
            name: "users".to_owned(),
            kind: "table".to_owned(),
            row_count: Some(2),
            columns: vec![
                ColumnSchema {
                    name: "id".to_owned(),
                    data_type: "INTEGER".to_owned(),
                    nullable: false,
                    primary_key: true,
                    default_value: None,
                    stats: None,
                },
                ColumnSchema {
                    name: "name".to_owned(),
                    data_type: "TEXT".to_owned(),
                    nullable: true,
                    primary_key: false,
                    default_value: None,
                    stats: None,
                },
            ],
        }],
        rows_by_table,
    }
}

#[test]
fn rejects_mutating_sql_comments_and_multi_statement() {
    assert!(validate_read_only_sql("SELECT id FROM users LIMIT 10").is_ok());
    assert!(validate_read_only_sql("SELECT 'DROP TABLE users' FROM users").is_ok());

    for bad in [
        "",
        "INSERT INTO users VALUES (1, 'x')",
        "UPDATE users SET name = 'x'",
        "DELETE FROM users",
        "DROP TABLE users",
        "ALTER TABLE users ADD COLUMN age INT",
        "CREATE TABLE evil (id INT)",
        "TRUNCATE TABLE users",
        "PRAGMA table_info(users)",
        "ATTACH DATABASE 'a.db' AS a",
        "DETACH DATABASE a",
        "COPY users TO '/tmp/out.csv'",
        "GRANT ALL ON users TO public",
        "REVOKE ALL ON users FROM public",
        "SELECT 1; DROP TABLE users",
        "SELECT 1 -- trailing comment",
        "SEL/*bypass*/ECT * FROM users",
        "WITH d AS (DELETE FROM users) SELECT * FROM d",
        "SELECT \"load_extension\"('evil.so')",
    ] {
        let err = validate_read_only_sql(bad).expect_err("must reject unsafe SQL");
        assert_eq!(err.code, "readonly_violation", "sql={bad}");
    }
}

#[test]
fn enforces_magic_header_pagination_limits_and_csv_escaping() {
    assert!(has_sqlite_magic(b"SQLite format 3\0tail"));
    assert!(!has_sqlite_magic(b"PAR1\x00\x00"));
    assert_eq!(clamp_limit(Some(9999)), MAX_PAGE_SIZE);
    assert_eq!(clamp_limit(None), DEFAULT_PAGE_SIZE);
    assert_eq!(clamp_offset(Some(2_000_000)), MAX_OFFSET);

    let big_rows: Vec<Vec<Value>> = (0..600)
        .map(|i| vec![json!(i), json!("x".repeat(300))])
        .collect();
    let mut snap = sample_snapshot();
    snap.rows_by_table.insert("users".to_owned(), big_rows);
    let host = FakeSqliteHost {
        can_read: true,
        snapshot: Some(snap),
    };
    let page = SqliteViewer::tool_run_select(
        &host,
        &json!({ "documentId": "db-1", "sql": "SELECT * FROM users", "limit": 9999 }),
    )
    .expect("run select");
    assert_eq!(page["truncatedByBytes"], true);
    assert!(serde_json::to_vec(&page).unwrap().len() <= MAX_PAYLOAD_BYTES);

    assert_eq!(neutralize_csv_formula("=CMD()"), "'=CMD()");
    assert_eq!(neutralize_csv_formula("  -1"), "'  -1");
    let csv = format_rows_as_csv(
        &["id".to_owned(), "name".to_owned()],
        &[vec![json!(1), json!("=SUM(A1)")]],
    );
    assert!(csv.contains("\"'=SUM(A1)\""));
}

#[test]
fn handles_unconfigured_permission_denied_and_describe_stats() {
    let denied = FakeSqliteHost {
        can_read: false,
        snapshot: Some(sample_snapshot()),
    };
    assert_eq!(
        SqliteViewer::tool_list_tables(&denied, &json!({ "documentId": "db-1" }))
            .unwrap_err()
            .code,
        "permission_denied"
    );

    let empty = FakeSqliteHost {
        can_read: true,
        snapshot: None,
    };
    let res = SqliteViewer::tool_list_tables(&empty, &json!({ "documentId": "missing" }))
        .expect("unconfigured");
    assert_eq!(res["status"], "unconfigured");
    assert_eq!(res["tables"], json!([]));

    let host = FakeSqliteHost {
        can_read: true,
        snapshot: Some(sample_snapshot()),
    };
    let desc = SqliteViewer::tool_describe_table(
        &host,
        &json!({ "documentId": "db-1", "table": "users" }),
    )
    .expect("describe");
    assert_eq!(desc["status"], "ok");
    assert_eq!(desc["columns"][0]["stats"]["distinctCount"], 2);

    let filtered = SqliteViewer::tool_run_select(
        &host,
        &json!({
            "documentId": "db-1",
            "sql": "SELECT name FROM users WHERE id = 2 ORDER BY id DESC LIMIT 1"
        }),
    )
    .expect("filtered select");
    assert_eq!(filtered["columns"], json!(["name"]));
    assert_eq!(filtered["rows"], json!([["=SUM(A1:A2)"]]));
}

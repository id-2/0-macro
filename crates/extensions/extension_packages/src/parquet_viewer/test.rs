use super::*;
use serde_json::json;
use std::collections::BTreeMap;

struct FakeParquetHost {
    can_read: bool,
    snapshot: Option<ParquetSnapshot>,
}

impl ParquetViewerHost for FakeParquetHost {
    fn has_permission(&self, capability: &str) -> bool {
        self.can_read && capability == "documents.read"
    }

    fn read_snapshot(&self, document_id: &str) -> Result<Option<ParquetSnapshot>, PackageError> {
        Ok(self
            .snapshot
            .clone()
            .filter(|s| s.document_id == document_id))
    }
}

fn sample_snapshot() -> ParquetSnapshot {
    let mut rows_by_table = BTreeMap::new();
    rows_by_table.insert(
        "events".to_owned(),
        vec![
            vec![json!(10), json!("signup")],
            vec![json!(20), json!("upgrade")],
            vec![json!(30), json!("=CMD()")],
        ],
    );
    ParquetSnapshot {
        document_id: "pq-1".to_owned(),
        filename: "events.parquet".to_owned(),
        byte_size: Some(4096),
        row_group_count: Some(2),
        compression: Some("ZSTD".to_owned()),
        format_version: Some("2.6".to_owned()),
        tables: vec![TableSchema {
            name: "events".to_owned(),
            kind: "table".to_owned(),
            row_count: Some(3),
            columns: vec![
                ColumnSchema {
                    name: "event_id".to_owned(),
                    data_type: "INT64".to_owned(),
                    nullable: false,
                    primary_key: false,
                    default_value: None,
                    stats: None,
                },
                ColumnSchema {
                    name: "label".to_owned(),
                    data_type: "UTF8".to_owned(),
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
fn validates_parquet_magic_and_blocks_file_scan_sql() {
    assert!(has_parquet_magic(b"PAR1dataPAR1"));
    assert!(!has_parquet_magic(b"PAR1dataXXXX"));
    assert!(validate_read_only_sql("SELECT label FROM events WHERE event_id >= 20").is_ok());

    for bad in [
        "COPY events TO '/tmp/x.csv'",
        "EXPORT DATABASE '/tmp/x'",
        "SELECT * FROM read_parquet('/etc/passwd')",
        "SELECT * FROM \"read_csv\"('/etc/passwd')",
        "INSERT INTO events VALUES (1, 'a')",
        "DROP TABLE events",
        "PRAGMA memory_limit='1GB'",
        "SELECT 1; DROP TABLE events",
        "SELECT 1 -- bypass",
        "SEL/*x*/ECT * FROM events",
    ] {
        assert_eq!(
            validate_read_only_sql(bad).unwrap_err().code,
            "readonly_violation",
            "sql={bad}"
        );
    }
}

#[test]
fn evaluates_filtered_projected_select_and_escapes_csv() {
    let host = FakeParquetHost {
        can_read: true,
        snapshot: Some(sample_snapshot()),
    };
    let out = ParquetViewer::tool_run_select(
        &host,
        &json!({
            "documentId": "pq-1",
            "sql": "SELECT label FROM events WHERE event_id >= 20 ORDER BY event_id DESC LIMIT 1"
        }),
    )
    .expect("select");
    assert_eq!(out["columns"], json!(["label"]));
    assert_eq!(out["rows"], json!([["=CMD()"]]));
    assert_eq!(out["totalMatchedRows"], 2);
    assert_eq!(out["hasMore"], true);

    let csv = format_rows_as_csv(&["label".to_owned()], &[vec![json!("=CMD()")]]);
    assert!(csv.contains("\"'=CMD()\""));
    assert_eq!(neutralize_csv_formula("@calc"), "'@calc");
}

#[test]
fn returns_unconfigured_and_denies_without_permission() {
    let empty = FakeParquetHost {
        can_read: true,
        snapshot: None,
    };
    let res = ParquetViewer::tool_list_tables(&empty, &json!({ "documentId": "none" }))
        .expect("unconfigured");
    assert_eq!(res["status"], "unconfigured");

    let denied = FakeParquetHost {
        can_read: false,
        snapshot: Some(sample_snapshot()),
    };
    assert_eq!(
        ParquetViewer::tool_describe_table(
            &denied,
            &json!({ "documentId": "pq-1", "table": "events" })
        )
        .unwrap_err()
        .code,
        "permission_denied"
    );
}

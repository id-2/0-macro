use super::*;
use serde_json::json;

struct FakeJsonlHost {
    can_read: bool,
    payload: Option<(String, String)>,
}

impl JsonlViewerHost for FakeJsonlHost {
    fn has_permission(&self, capability: &str) -> bool {
        self.can_read && capability == "documents.read"
    }

    fn read_jsonl_text(
        &self,
        _document_id: &str,
    ) -> Result<Option<(String, String)>, PackageError> {
        Ok(self.payload.clone())
    }
}

const SAMPLE_NDJSON: &str = r#"{"id": 1, "event": "open", "score": 10}
{broken json line
{"id": 2, "event": "=SUM(A1)", "score": null}
{"id": 3, "event": "close", "score": 30}"#;

#[test]
fn parses_jsonl_schema_stats_and_flags_malformed_lines() {
    let snap = parse_jsonl_text("log-1", "events.jsonl", SAMPLE_NDJSON);
    assert_eq!(snap.line_count, 4);
    assert_eq!(snap.valid_line_count, 3);
    assert_eq!(snap.malformed_line_count, 1);
    assert_eq!(snap.malformed_line_numbers, vec![2]);

    let score = snap.tables[0]
        .columns
        .iter()
        .find(|c| c.name == "score")
        .expect("score col");
    assert_eq!(score.data_type, "number");
    assert!(score.nullable);
    assert_eq!(score.stats.as_ref().unwrap().null_count, 1);
    assert_eq!(score.stats.as_ref().unwrap().distinct_count, 2);
}

#[test]
fn blocks_unsafe_sql_and_runs_filtered_select() {
    for bad in [
        "DROP TABLE records",
        "INSERT INTO records VALUES (1)",
        "SELECT * FROM read_json('/etc/passwd')",
        "SELECT * FROM \"load_file\"('/etc/passwd')",
        "SELECT 1; DELETE FROM records",
        "SELECT 1 -- comment",
        "SEL/*x*/ECT * FROM records",
    ] {
        assert_eq!(
            validate_read_only_sql(bad).unwrap_err().code,
            "readonly_violation",
            "sql={bad}"
        );
    }

    let host = FakeJsonlHost {
        can_read: true,
        payload: Some(("events.jsonl".to_owned(), SAMPLE_NDJSON.to_owned())),
    };
    let res = JsonlViewer::tool_run_select(
        &host,
        &json!({
            "documentId": "log-1",
            "sql": "SELECT event FROM records WHERE id >= 2 ORDER BY id ASC LIMIT 1"
        }),
    )
    .expect("run select");
    assert_eq!(res["columns"], json!(["event"]));
    assert_eq!(res["rows"], json!([["=SUM(A1)"]]));
    assert_eq!(res["totalMatchedRows"], 2);
    assert_eq!(res["hasMore"], true);

    let csv = format_rows_as_csv(&["event".to_owned()], &[vec![json!("=SUM(A1)")]]);
    assert!(csv.contains("\"'=SUM(A1)\""));
}

#[test]
fn handles_unconfigured_and_permission_denied() {
    let empty = FakeJsonlHost {
        can_read: true,
        payload: None,
    };
    let out = JsonlViewer::tool_list_tables(&empty, &json!({ "documentId": "none" }))
        .expect("unconfigured");
    assert_eq!(out["status"], "unconfigured");

    let denied = FakeJsonlHost {
        can_read: false,
        payload: Some(("a.jsonl".to_owned(), "{}".to_owned())),
    };
    assert_eq!(
        JsonlViewer::tool_describe_table(
            &denied,
            &json!({ "documentId": "a", "table": "records" })
        )
        .unwrap_err()
        .code,
        "permission_denied"
    );
}

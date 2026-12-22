use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const PACKAGE_ID: &str = "rox.parquet-viewer";
pub const VERSION: &str = "0.1.0";
pub const HANDLERS: &[&str] = &["toolListTables", "toolDescribeTable", "toolRunSelect"];

pub const PARQUET_MAGIC: &[u8; 4] = b"PAR1";
pub const DEFAULT_PAGE_SIZE: usize = 50;
pub const MAX_PAGE_SIZE: usize = 500;
pub const MAX_OFFSET: usize = 1_000_000;
pub const MAX_PAYLOAD_BYTES: usize = 65_536;
pub const MAX_SQL_BYTES: usize = 8_192;

const FORBIDDEN_KEYWORDS: &[&str] = &[
    "insert",
    "update",
    "delete",
    "drop",
    "alter",
    "create",
    "truncate",
    "replace",
    "merge",
    "upsert",
    "pragma",
    "attach",
    "detach",
    "copy",
    "grant",
    "revoke",
    "vacuum",
    "reindex",
    "analyze",
    "begin",
    "commit",
    "rollback",
    "savepoint",
    "release",
    "call",
    "exec",
    "execute",
    "prepare",
    "deallocate",
    "do",
    "set",
    "reset",
    "lock",
    "unlock",
    "comment",
    "explain",
    "load",
    "install",
    "export",
    "import",
    "into",
    "read_parquet",
    "read_csv",
    "read_csv_auto",
    "read_json",
    "parquet_scan",
];

const FORBIDDEN_IDENTIFIERS: &[&str] = &[
    "read_parquet",
    "read_csv",
    "read_csv_auto",
    "read_json",
    "parquet_scan",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageError {
    pub code: &'static str,
    pub detail: String,
}

impl PackageError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for PackageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for PackageError {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ColumnStats {
    pub non_null_count: usize,
    pub null_count: usize,
    pub distinct_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_value: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ColumnSchema {
    pub name: String,
    pub data_type: String,
    pub nullable: bool,
    pub primary_key: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stats: Option<ColumnStats>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableSchema {
    pub name: String,
    pub kind: String,
    pub row_count: Option<usize>,
    pub columns: Vec<ColumnSchema>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParquetSnapshot {
    pub document_id: String,
    pub filename: String,
    pub byte_size: Option<u64>,
    pub row_group_count: Option<u32>,
    pub compression: Option<String>,
    pub format_version: Option<String>,
    pub tables: Vec<TableSchema>,
    #[serde(default)]
    pub rows_by_table: BTreeMap<String, Vec<Vec<Value>>>,
}

pub trait ParquetViewerHost {
    fn has_permission(&self, capability: &str) -> bool;
    fn read_snapshot(&self, document_id: &str) -> Result<Option<ParquetSnapshot>, PackageError>;
}

pub fn has_parquet_magic(bytes: &[u8]) -> bool {
    bytes.len() >= 8 && &bytes[..4] == PARQUET_MAGIC && &bytes[bytes.len() - 4..] == PARQUET_MAGIC
}

pub fn clamp_limit(value: Option<u64>) -> usize {
    value
        .map(|v| v.clamp(1, MAX_PAGE_SIZE as u64) as usize)
        .unwrap_or(DEFAULT_PAGE_SIZE)
}

pub fn clamp_offset(value: Option<u64>) -> usize {
    value
        .map(|v| v.min(MAX_OFFSET as u64) as usize)
        .unwrap_or(0)
}

pub fn validate_read_only_sql(raw: &str) -> Result<String, PackageError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(PackageError::new(
            "readonly_violation",
            "SQL query is empty",
        ));
    }
    if trimmed.len() > MAX_SQL_BYTES {
        return Err(PackageError::new(
            "readonly_violation",
            format!("SQL exceeds {MAX_SQL_BYTES} bytes"),
        ));
    }
    for b in trimmed.bytes() {
        if b == 0 || (b < 0x20 && b != b'\t' && b != b'\n' && b != b'\r') {
            return Err(PackageError::new(
                "readonly_violation",
                "SQL contains disallowed control characters",
            ));
        }
    }

    let bytes = trimmed.as_bytes();
    let mut i = 0;
    let mut in_single = false;
    let mut unquoted_words = Vec::new();

    while i < bytes.len() {
        let ch = bytes[i];
        let next = bytes.get(i + 1).copied();
        if in_single {
            if ch == b'\'' && next == Some(b'\'') {
                i += 2;
                continue;
            }
            if ch == b'\'' {
                in_single = false;
            }
            i += 1;
            continue;
        }
        if ch == b'"' || ch == b'`' {
            let quote = ch;
            i += 1;
            let mut ident = String::new();
            let mut closed = false;
            while i < bytes.len() {
                let qch = bytes[i];
                let qnext = bytes.get(i + 1).copied();
                if qch == quote && qnext == Some(quote) {
                    ident.push(quote as char);
                    i += 2;
                    continue;
                }
                if qch == quote {
                    closed = true;
                    i += 1;
                    break;
                }
                ident.push(qch as char);
                i += 1;
            }
            if !closed {
                return Err(PackageError::new(
                    "readonly_violation",
                    "Unterminated quoted identifier",
                ));
            }
            if FORBIDDEN_IDENTIFIERS.contains(&ident.to_ascii_lowercase().as_str()) {
                return Err(PackageError::new(
                    "readonly_violation",
                    format!("Disallowed file-scan identifier: {ident}"),
                ));
            }
            continue;
        }
        if ch == b'-' && next == Some(b'-') {
            return Err(PackageError::new(
                "readonly_violation",
                "Line comments (--) are not allowed",
            ));
        }
        if (ch == b'/' && next == Some(b'*')) || (ch == b'*' && next == Some(b'/')) {
            return Err(PackageError::new(
                "readonly_violation",
                "Block comments (/* */) are not allowed",
            ));
        }
        if ch == b';' {
            return Err(PackageError::new(
                "readonly_violation",
                "Semicolons and multi-statement SQL are not allowed",
            ));
        }
        if ch == b'\'' {
            in_single = true;
            i += 1;
            continue;
        }
        if ch.is_ascii_alphabetic() || ch == b'_' {
            let start = i;
            i += 1;
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'$')
            {
                i += 1;
            }
            unquoted_words.push(trimmed[start..i].to_ascii_lowercase());
            continue;
        }
        i += 1;
    }

    if in_single {
        return Err(PackageError::new(
            "readonly_violation",
            "Unterminated quoted string literal",
        ));
    }

    for word in &unquoted_words {
        if FORBIDDEN_KEYWORDS.contains(&word.as_str()) {
            return Err(PackageError::new(
                "readonly_violation",
                format!("Disallowed SQL keyword: {}", word.to_ascii_uppercase()),
            ));
        }
    }

    match unquoted_words.first().map(String::as_str) {
        Some("select") | Some("with") => {}
        _ => {
            return Err(PackageError::new(
                "readonly_violation",
                "Only single SELECT or WITH queries are allowed",
            ));
        }
    }

    Ok(trimmed.to_owned())
}

pub fn compute_column_stats(rows: &[Vec<Value>], col_index: usize) -> ColumnStats {
    let mut non_null_count = 0usize;
    let mut null_count = 0usize;
    let mut distinct = BTreeSet::new();
    let mut all_numeric = true;
    let mut min_num: Option<f64> = None;
    let mut max_num: Option<f64> = None;
    let mut min_str: Option<String> = None;
    let mut max_str: Option<String> = None;

    for row in rows {
        let cell = row.get(col_index).unwrap_or(&Value::Null);
        if cell.is_null() {
            null_count += 1;
            continue;
        }
        non_null_count += 1;
        let text = match cell {
            Value::String(s) => s.clone(),
            Value::Bool(b) => b.to_string(),
            Value::Number(n) => n.to_string(),
            other => other.to_string(),
        };
        distinct.insert(text.clone());
        if let Some(num) = cell.as_f64() {
            if num.is_finite() {
                min_num = Some(min_num.map_or(num, |m| m.min(num)));
                max_num = Some(max_num.map_or(num, |m| m.max(num)));
            } else {
                all_numeric = false;
            }
        } else {
            all_numeric = false;
        }
        min_str = Some(match min_str {
            Some(cur) if cur <= text => cur,
            _ => text.clone(),
        });
        max_str = Some(match max_str {
            Some(cur) if cur >= text => cur,
            _ => text,
        });
    }

    ColumnStats {
        non_null_count,
        null_count,
        distinct_count: distinct.len(),
        min_value: if non_null_count == 0 {
            None
        } else if all_numeric {
            min_num.map(|n| n.to_string())
        } else {
            min_str
        },
        max_value: if non_null_count == 0 {
            None
        } else if all_numeric {
            max_num.map(|n| n.to_string())
        } else {
            max_str
        },
    }
}

pub fn neutralize_csv_formula(raw: &str) -> String {
    if raw.is_empty() {
        return String::new();
    }
    if matches!(raw.as_bytes()[0], b'=' | b'+' | b'-' | b'@' | b'\t' | b'\r') {
        return format!("'{raw}");
    }
    if let Some(ch) = raw.trim_start().as_bytes().first()
        && matches!(ch, b'=' | b'+' | b'-' | b'@')
    {
        return format!("'{raw}");
    }
    raw.to_owned()
}

pub fn format_rows_as_csv(columns: &[String], rows: &[Vec<Value>]) -> String {
    let escape = |value: &Value| -> String {
        if value.is_null() {
            return String::new();
        }
        let text = match value {
            Value::Number(n) => n.to_string(),
            Value::Bool(b) => b.to_string(),
            Value::String(s) => neutralize_csv_formula(s),
            other => neutralize_csv_formula(&other.to_string()),
        };
        if text.contains([',', '"', '\r', '\n']) || text.starts_with('\'') {
            format!("\"{}\"", text.replace('"', "\"\""))
        } else {
            text
        }
    };
    let mut lines = Vec::with_capacity(rows.len() + 1);
    lines.push(
        columns
            .iter()
            .map(|c| escape(&Value::String(c.clone())))
            .collect::<Vec<_>>()
            .join(","),
    );
    for row in rows {
        lines.push(
            (0..columns.len())
                .map(|i| escape(row.get(i).unwrap_or(&Value::Null)))
                .collect::<Vec<_>>()
                .join(","),
        );
    }
    lines.join("\n")
}

fn require_document_id(input: &Value) -> Result<String, PackageError> {
    input
        .get("documentId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 128)
        .map(str::to_owned)
        .ok_or_else(|| PackageError::new("invalid_input", "documentId is required"))
}

fn evaluate_simple_select(
    sql: &str,
    columns: &[String],
    rows: &[Vec<Value>],
) -> Result<(Vec<String>, Vec<Vec<Value>>, Option<usize>, Option<usize>), PackageError> {
    let lower = sql.to_ascii_lowercase();
    let Some(from_pos) = find_keyword_outside_quotes(&lower, "from") else {
        return Err(PackageError::new(
            "unsupported_query",
            "SELECT statement requires a FROM clause",
        ));
    };
    let proj_raw = sql[6..from_pos].trim();
    if proj_raw.is_empty() {
        return Err(PackageError::new(
            "unsupported_query",
            "Missing SELECT projection list",
        ));
    }

    let after_from = sql[from_pos + 4..].trim();
    let mut parts = after_from.splitn(2, char::is_whitespace);
    let _table_tok = parts.next().unwrap_or("");
    let rest = parts.next().unwrap_or("").trim();

    let (where_clause, rest) = split_clause(rest, "where", &["order", "limit", "offset"]);
    let (order_clause, rest) = split_clause(rest, "order", &["limit", "offset"]);
    let (limit_clause, rest) = split_clause(rest, "limit", &["offset"]);
    let (offset_clause, trailing) = split_clause(rest, "offset", &[]);
    if !trailing.trim().is_empty() {
        return Err(PackageError::new(
            "unsupported_query",
            format!("Unsupported trailing clause: {trailing}"),
        ));
    }

    let mut working: Vec<Vec<Value>> = rows.to_vec();
    if let Some(w) = where_clause {
        let mut filtered = Vec::new();
        for row in working {
            let mut keep = true;
            for pred in w.split(" AND ").flat_map(|s| s.split(" and ")) {
                let pred = pred.trim();
                if pred.is_empty() {
                    continue;
                }
                if !eval_predicate(&row, columns, pred)? {
                    keep = false;
                    break;
                }
            }
            if keep {
                filtered.push(row);
            }
        }
        working = filtered;
    }

    if let Some(ord) = order_clause {
        let cleaned = ord
            .trim()
            .strip_prefix("BY ")
            .or_else(|| ord.trim().strip_prefix("by "))
            .ok_or_else(|| PackageError::new("unsupported_query", "Invalid ORDER BY clause"))?;
        let mut ord_parts = cleaned.split_whitespace();
        let col_raw = ord_parts
            .next()
            .ok_or_else(|| PackageError::new("unsupported_query", "Missing ORDER BY column"))?;
        let desc = ord_parts
            .next()
            .map(|d| d.eq_ignore_ascii_case("desc"))
            .unwrap_or(false);
        let col_name = col_raw.trim_matches(|c| matches!(c, '"' | '`'));
        let col_idx = columns
            .iter()
            .position(|c| c.eq_ignore_ascii_case(col_name))
            .ok_or_else(|| {
                PackageError::new(
                    "unknown_column",
                    format!("Unknown ORDER BY column: {col_name}"),
                )
            })?;
        working.sort_by(|a, b| {
            let ord = cmp_values(
                a.get(col_idx).unwrap_or(&Value::Null),
                b.get(col_idx).unwrap_or(&Value::Null),
            );
            if desc { ord.reverse() } else { ord }
        });
    }

    let (out_cols, out_rows) = project_rows(proj_raw, columns, working)?;
    let sql_limit = match limit_clause {
        Some(l) => Some(
            l.trim()
                .parse::<usize>()
                .map_err(|_| PackageError::new("unsupported_query", "Invalid LIMIT value"))?,
        ),
        None => None,
    };
    let sql_offset = match offset_clause {
        Some(o) => Some(
            o.trim()
                .parse::<usize>()
                .map_err(|_| PackageError::new("unsupported_query", "Invalid OFFSET value"))?,
        ),
        None => None,
    };
    Ok((out_cols, out_rows, sql_limit, sql_offset))
}

fn find_keyword_outside_quotes(lower_sql: &str, keyword: &str) -> Option<usize> {
    let bytes = lower_sql.as_bytes();
    let kw = keyword.as_bytes();
    let mut i = 0;
    let mut in_single = false;
    let mut in_double = false;
    while i < bytes.len() {
        let ch = bytes[i];
        if in_single {
            if ch == b'\'' {
                in_single = false;
            }
            i += 1;
            continue;
        }
        if in_double {
            if ch == b'"' {
                in_double = false;
            }
            i += 1;
            continue;
        }
        if ch == b'\'' {
            in_single = true;
            i += 1;
            continue;
        }
        if ch == b'"' {
            in_double = true;
            i += 1;
            continue;
        }
        if bytes[i..].starts_with(kw) {
            let prev_ok = i == 0 || bytes[i - 1].is_ascii_whitespace();
            let next_ok = i + kw.len() == bytes.len() || bytes[i + kw.len()].is_ascii_whitespace();
            if prev_ok && next_ok {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

fn split_clause<'a>(rest: &'a str, kw: &str, stops: &[&str]) -> (Option<&'a str>, &'a str) {
    let lower = rest.to_ascii_lowercase();
    let trimmed_start = lower.len() - lower.trim_start().len();
    let head = &lower[trimmed_start..];
    if !head.starts_with(kw)
        || head
            .as_bytes()
            .get(kw.len())
            .is_some_and(|b| !b.is_ascii_whitespace())
    {
        return (None, rest);
    }
    let body_start = trimmed_start + kw.len();
    let body = &rest[body_start..];
    let body_lower = body.to_ascii_lowercase();
    let mut end = body.len();
    for stop in stops {
        if let Some(pos) = find_keyword_outside_quotes(&body_lower, stop) {
            end = end.min(pos);
        }
    }
    (Some(body[..end].trim()), body[end..].trim())
}

fn eval_predicate(row: &[Value], columns: &[String], pred: &str) -> Result<bool, PackageError> {
    let lower = pred.to_ascii_lowercase();
    if let Some(pos) = lower.find(" is not null") {
        let col = pred[..pos].trim().trim_matches(|c| matches!(c, '"' | '`'));
        let idx = columns
            .iter()
            .position(|c| c.eq_ignore_ascii_case(col))
            .ok_or_else(|| PackageError::new("unknown_column", format!("Unknown column: {col}")))?;
        return Ok(!row.get(idx).unwrap_or(&Value::Null).is_null());
    }
    if let Some(pos) = lower.find(" is null") {
        let col = pred[..pos].trim().trim_matches(|c| matches!(c, '"' | '`'));
        let idx = columns
            .iter()
            .position(|c| c.eq_ignore_ascii_case(col))
            .ok_or_else(|| PackageError::new("unknown_column", format!("Unknown column: {col}")))?;
        return Ok(row.get(idx).unwrap_or(&Value::Null).is_null());
    }
    for op in ["!=", "<>", "<=", ">=", "=", "<", ">"] {
        if let Some(pos) = pred.find(op) {
            let col = pred[..pos].trim().trim_matches(|c| matches!(c, '"' | '`'));
            let rhs = parse_literal(pred[pos + op.len()..].trim());
            let idx = columns
                .iter()
                .position(|c| c.eq_ignore_ascii_case(col))
                .ok_or_else(|| {
                    PackageError::new("unknown_column", format!("Unknown column: {col}"))
                })?;
            let cell = row.get(idx).unwrap_or(&Value::Null);
            if cell.is_null() || rhs.is_null() {
                return Ok(matches!(op, "!=" | "<>") && cell != &rhs);
            }
            let ord = cmp_values(cell, &rhs);
            return Ok(match op {
                "=" => ord == std::cmp::Ordering::Equal,
                "!=" | "<>" => ord != std::cmp::Ordering::Equal,
                "<" => ord == std::cmp::Ordering::Less,
                "<=" => ord != std::cmp::Ordering::Greater,
                ">" => ord == std::cmp::Ordering::Greater,
                ">=" => ord != std::cmp::Ordering::Less,
                _ => false,
            });
        }
    }
    Err(PackageError::new(
        "unsupported_query",
        format!("Unsupported WHERE predicate: {pred}"),
    ))
}

fn parse_literal(raw: &str) -> Value {
    if raw.len() >= 2 && raw.starts_with('\'') && raw.ends_with('\'') {
        return Value::String(raw[1..raw.len() - 1].replace("''", "'"));
    }
    if raw.eq_ignore_ascii_case("true") {
        return Value::Bool(true);
    }
    if raw.eq_ignore_ascii_case("false") {
        return Value::Bool(false);
    }
    if raw.eq_ignore_ascii_case("null") {
        return Value::Null;
    }
    if let Ok(n) = raw.parse::<i64>() {
        return json!(n);
    }
    if let Ok(f) = raw.parse::<f64>()
        && f.is_finite()
    {
        return json!(f);
    }
    Value::String(raw.to_owned())
}

fn cmp_values(a: &Value, b: &Value) -> std::cmp::Ordering {
    match (a.as_f64(), b.as_f64()) {
        (Some(an), Some(bn)) => an.total_cmp(&bn),
        _ => a.to_string().cmp(&b.to_string()),
    }
}

fn project_rows(
    proj_raw: &str,
    columns: &[String],
    rows: Vec<Vec<Value>>,
) -> Result<(Vec<String>, Vec<Vec<Value>>), PackageError> {
    if proj_raw == "*" {
        return Ok((columns.to_vec(), rows));
    }
    let mut indices = Vec::new();
    let mut out_cols = Vec::new();
    for item in proj_raw.split(',') {
        let trimmed = item.trim();
        let (col_part, alias_part) = if let Some(pos) = trimmed.to_ascii_lowercase().find(" as ") {
            (trimmed[..pos].trim(), Some(trimmed[pos + 4..].trim()))
        } else {
            (trimmed, None)
        };
        let col_name = col_part.trim_matches(|c| matches!(c, '"' | '`'));
        let idx = columns
            .iter()
            .position(|c| c.eq_ignore_ascii_case(col_name))
            .ok_or_else(|| {
                PackageError::new("unknown_column", format!("Unknown column: {col_name}"))
            })?;
        indices.push(idx);
        out_cols.push(
            alias_part
                .map(|a| a.trim_matches(|c| matches!(c, '"' | '`')).to_owned())
                .unwrap_or_else(|| columns[idx].clone()),
        );
    }
    let out_rows = rows
        .into_iter()
        .map(|row| {
            indices
                .iter()
                .map(|idx| row.get(*idx).cloned().unwrap_or(Value::Null))
                .collect()
        })
        .collect();
    Ok((out_cols, out_rows))
}

fn extract_from_table(sql: &str) -> Option<String> {
    let lower = sql.to_ascii_lowercase();
    let pos = find_keyword_outside_quotes(&lower, "from")?;
    let raw = sql[pos + 4..].split_whitespace().next()?;
    let last = raw.rsplit('.').next().unwrap_or(raw);
    let cleaned = last.trim_matches(|c| matches!(c, '"' | '`'));
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned.to_owned())
    }
}

fn paginate_rows(
    document_id: &str,
    sql: &str,
    columns: Vec<String>,
    matched_rows: Vec<Vec<Value>>,
    limit: usize,
    offset: usize,
) -> Value {
    let total = matched_rows.len();
    let mut selected: Vec<Vec<Value>> = matched_rows.into_iter().skip(offset).take(limit).collect();
    let mut truncated_by_bytes = false;
    loop {
        let envelope = json!({
            "status": if selected.is_empty() { "empty" } else { "ok" },
            "format": "parquet",
            "documentId": document_id,
            "readOnly": true,
            "sql": sql,
            "columns": columns,
            "rows": selected,
            "totalMatchedRows": total,
            "returnedRows": selected.len(),
            "limit": limit,
            "offset": offset,
            "hasMore": offset + selected.len() < total,
            "truncatedByBytes": truncated_by_bytes,
        });
        let size = serde_json::to_vec(&envelope).map(|v| v.len()).unwrap_or(0);
        if size <= MAX_PAYLOAD_BYTES || selected.is_empty() {
            return envelope;
        }
        selected.pop();
        truncated_by_bytes = true;
    }
}

pub struct ParquetViewer;

impl ParquetViewer {
    pub fn tool_list_tables<H: ParquetViewerHost>(
        host: &H,
        input: &Value,
    ) -> Result<Value, PackageError> {
        if !host.has_permission("documents.read") {
            return Err(PackageError::new(
                "permission_denied",
                "documents.read permission is required",
            ));
        }
        let document_id = require_document_id(input)?;
        let limit = clamp_limit(input.get("limit").and_then(Value::as_u64));
        let offset = clamp_offset(input.get("offset").and_then(Value::as_u64));

        let Some(snapshot) = host.read_snapshot(&document_id)? else {
            return Ok(json!({
                "status": "unconfigured",
                "format": "parquet",
                "documentId": document_id,
                "readOnly": true,
                "tables": [],
                "totalTables": 0,
                "returnedTables": 0,
                "offset": offset,
                "hasMore": false,
                "truncatedByBytes": false
            }));
        };

        let total = snapshot.tables.len();
        let mut tables: Vec<Value> = snapshot
            .tables
            .iter()
            .skip(offset)
            .take(limit)
            .map(|tbl| {
                json!({
                    "name": tbl.name,
                    "kind": tbl.kind,
                    "rowCount": tbl.row_count,
                    "columnCount": tbl.columns.len(),
                })
            })
            .collect();
        let mut truncated_by_bytes = false;
        loop {
            let envelope = json!({
                "status": if total == 0 { "empty" } else { "ok" },
                "format": "parquet",
                "documentId": document_id,
                "filename": snapshot.filename,
                "byteSize": snapshot.byte_size,
                "rowGroupCount": snapshot.row_group_count,
                "compression": snapshot.compression,
                "formatVersion": snapshot.format_version,
                "readOnly": true,
                "tables": tables,
                "totalTables": total,
                "returnedTables": tables.len(),
                "offset": offset,
                "hasMore": offset + tables.len() < total,
                "truncatedByBytes": truncated_by_bytes,
            });
            let size = serde_json::to_vec(&envelope).map(|v| v.len()).unwrap_or(0);
            if size <= MAX_PAYLOAD_BYTES || tables.is_empty() {
                return Ok(envelope);
            }
            tables.pop();
            truncated_by_bytes = true;
        }
    }

    pub fn tool_describe_table<H: ParquetViewerHost>(
        host: &H,
        input: &Value,
    ) -> Result<Value, PackageError> {
        if !host.has_permission("documents.read") {
            return Err(PackageError::new(
                "permission_denied",
                "documents.read permission is required",
            ));
        }
        let document_id = require_document_id(input)?;
        let table_name = input
            .get("table")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.len() <= 128)
            .ok_or_else(|| PackageError::new("invalid_input", "table is required"))?;

        let Some(snapshot) = host.read_snapshot(&document_id)? else {
            return Ok(json!({
                "status": "unconfigured",
                "format": "parquet",
                "documentId": document_id,
                "readOnly": true,
                "table": table_name
            }));
        };
        let Some(table) = snapshot
            .tables
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case(table_name))
        else {
            return Ok(json!({
                "status": "not_found",
                "format": "parquet",
                "documentId": document_id,
                "readOnly": true,
                "table": table_name
            }));
        };

        let rows = snapshot.rows_by_table.get(&table.name);
        let columns: Vec<ColumnSchema> = table
            .columns
            .iter()
            .enumerate()
            .map(|(idx, col)| {
                let mut cloned = col.clone();
                if cloned.stats.is_none()
                    && let Some(r) = rows
                    && !r.is_empty()
                {
                    cloned.stats = Some(compute_column_stats(r, idx));
                }
                cloned
            })
            .collect();

        Ok(json!({
            "status": "ok",
            "format": "parquet",
            "documentId": document_id,
            "filename": snapshot.filename,
            "rowGroupCount": snapshot.row_group_count,
            "compression": snapshot.compression,
            "formatVersion": snapshot.format_version,
            "readOnly": true,
            "table": table.name,
            "kind": table.kind,
            "rowCount": table.row_count,
            "columns": columns
        }))
    }

    pub fn tool_run_select<H: ParquetViewerHost>(
        host: &H,
        input: &Value,
    ) -> Result<Value, PackageError> {
        if !host.has_permission("documents.read") {
            return Err(PackageError::new(
                "permission_denied",
                "documents.read permission is required",
            ));
        }
        let document_id = require_document_id(input)?;
        let raw_sql = input
            .get("sql")
            .and_then(Value::as_str)
            .ok_or_else(|| PackageError::new("invalid_input", "sql is required"))?;
        let sql = validate_read_only_sql(raw_sql)?;
        let limit = clamp_limit(input.get("limit").and_then(Value::as_u64));
        let offset = clamp_offset(input.get("offset").and_then(Value::as_u64));

        let Some(snapshot) = host.read_snapshot(&document_id)? else {
            return Ok(json!({
                "status": "unconfigured",
                "format": "parquet",
                "documentId": document_id,
                "readOnly": true,
                "sql": sql,
                "columns": [],
                "rows": [],
                "totalMatchedRows": 0,
                "returnedRows": 0,
                "limit": limit,
                "offset": offset,
                "hasMore": false,
                "truncatedByBytes": false
            }));
        };

        if !sql.to_ascii_lowercase().starts_with("select ") {
            return Err(PackageError::new(
                "unsupported_query",
                "Only simple SELECT queries are supported on local snapshots",
            ));
        }
        let Some(table_name) = extract_from_table(&sql) else {
            return Err(PackageError::new(
                "unsupported_query",
                "SELECT statement requires a FROM table",
            ));
        };
        let Some(table) = snapshot
            .tables
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case(&table_name))
        else {
            return Err(PackageError::new(
                "table_not_found",
                format!("Table not found: {table_name}"),
            ));
        };

        let source_cols: Vec<String> = table.columns.iter().map(|c| c.name.clone()).collect();
        let source_rows = snapshot
            .rows_by_table
            .get(&table.name)
            .cloned()
            .unwrap_or_default();
        let (out_cols, out_rows, sql_limit, sql_offset) =
            evaluate_simple_select(&sql, &source_cols, &source_rows)?;
        let eff_limit = sql_limit.map(|l| l.clamp(1, limit)).unwrap_or(limit);
        let eff_offset = sql_offset.map(|o| o.min(MAX_OFFSET)).unwrap_or(offset);

        Ok(paginate_rows(
            &document_id,
            &sql,
            out_cols,
            out_rows,
            eff_limit,
            eff_offset,
        ))
    }
}

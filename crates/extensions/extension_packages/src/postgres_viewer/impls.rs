use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const PACKAGE_ID: &str = "rox.postgres-viewer";
pub const VERSION: &str = "0.1.0";
pub const HANDLERS: &[&str] = &["toolListTables", "toolDescribeTable", "toolRunSelect"];

pub const PGDMP_MAGIC: &[u8; 5] = b"PGDMP";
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
    "listen",
    "notify",
    "unlisten",
    "discard",
    "cluster",
    "refresh",
    "security",
    "pg_read_file",
    "pg_read_binary_file",
    "pg_ls_dir",
    "pg_execute_server_program",
    "lo_import",
    "lo_export",
    "dblink",
    "dblink_exec",
];

const FORBIDDEN_IDENTIFIERS: &[&str] = &[
    "pg_read_file",
    "pg_read_binary_file",
    "pg_ls_dir",
    "pg_execute_server_program",
    "lo_import",
    "lo_export",
    "dblink",
    "dblink_exec",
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
    pub schema_name: String,
    pub kind: String,
    pub row_count: Option<usize>,
    pub columns: Vec<ColumnSchema>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PostgresSnapshot {
    pub document_id: String,
    pub filename: String,
    pub dump_format: String,
    pub pg_version: Option<String>,
    pub default_schema: String,
    pub tables: Vec<TableSchema>,
    #[serde(default)]
    pub rows_by_table: BTreeMap<String, Vec<Vec<Value>>>,
}

pub trait PostgresViewerHost {
    fn has_permission(&self, capability: &str) -> bool;
    fn read_snapshot(&self, document_id: &str) -> Result<Option<PostgresSnapshot>, PackageError>;
}

pub fn has_pgdump_magic(bytes: &[u8]) -> bool {
    bytes.len() >= PGDMP_MAGIC.len() && &bytes[..PGDMP_MAGIC.len()] == PGDMP_MAGIC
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

fn unquote_ident(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        trimmed[1..trimmed.len() - 1].replace("\"\"", "\"")
    } else {
        trimmed.to_owned()
    }
}

fn split_top_level_commas(expr: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut depth = 0usize;
    let mut in_single = false;
    let mut in_double = false;
    let chars: Vec<char> = expr.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if in_single {
            cur.push(ch);
            if ch == '\'' && chars.get(i + 1) == Some(&'\'') {
                cur.push('\'');
                i += 2;
                continue;
            }
            if ch == '\'' {
                in_single = false;
            }
            i += 1;
            continue;
        }
        if in_double {
            cur.push(ch);
            if ch == '"' {
                in_double = false;
            }
            i += 1;
            continue;
        }
        match ch {
            '\'' => {
                in_single = true;
                cur.push(ch);
            }
            '"' => {
                in_double = true;
                cur.push(ch);
            }
            '(' => {
                depth += 1;
                cur.push(ch);
            }
            ')' => {
                depth = depth.saturating_sub(1);
                cur.push(ch);
            }
            ',' if depth == 0 => {
                let piece = cur.trim().to_owned();
                if !piece.is_empty() {
                    parts.push(piece);
                }
                cur.clear();
            }
            _ => cur.push(ch),
        }
        i += 1;
    }
    let tail = cur.trim().to_owned();
    if !tail.is_empty() {
        parts.push(tail);
    }
    parts
}

pub fn parse_plain_sql_dump(document_id: &str, filename: &str, sql_text: &str) -> PostgresSnapshot {
    let version_re =
        Regex::new(r"(?i)(?:PostgreSQL|Dumped from) database version\s+([0-9.]+)").ok();
    let pg_version = version_re
        .and_then(|re| re.captures(sql_text))
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_owned());

    let create_re = Regex::new(
        r#"(?i)CREATE\s+TABLE\s+(?:IF\s+NOT\s+EXISTS\s+)?((?:"?[A-Za-z0-9_]+"?\.)?"?[A-Za-z0-9_]+"?)\s*\("#,
    )
    .expect("valid create table regex");
    let pk_re = Regex::new(r"(?i)^PRIMARY\s+KEY\s*\(([^)]+)\)").expect("valid pk regex");
    let constraint_re =
        Regex::new(r"(?i)^(CONSTRAINT|UNIQUE|CHECK|FOREIGN|EXCLUDE)\b").expect("valid constraint");
    let col_re = Regex::new(r#"(?s)^("?[A-Za-z0-9_]+"?)\s+(.+)$"#).expect("valid col regex");
    let default_re =
        Regex::new(r"(?i)\bDEFAULT\s+([^\s,]+(?:\([^)]*\))?)").expect("valid default regex");
    let pk_inline_re = Regex::new(r"(?i)\bPRIMARY\s+KEY\b").expect("valid inline pk regex");
    let not_null_re = Regex::new(r"(?i)\bNOT\s+NULL\b").expect("valid not null regex");

    let mut tables = Vec::new();
    for cap in create_re.captures_iter(sql_text) {
        let Some(full) = cap.get(0) else { continue };
        let Some(name_match) = cap.get(1) else {
            continue;
        };
        let open_paren = full.end() - 1;
        let bytes = sql_text.as_bytes();
        let mut depth = 0usize;
        let mut close_paren = None;
        let mut in_single = false;
        let mut i = open_paren;
        while i < bytes.len() {
            let b = bytes[i];
            if in_single {
                if b == b'\'' && bytes.get(i + 1) == Some(&b'\'') {
                    i += 2;
                    continue;
                }
                if b == b'\'' {
                    in_single = false;
                }
                i += 1;
                continue;
            }
            if b == b'\'' {
                in_single = true;
            } else if b == b'(' {
                depth += 1;
            } else if b == b')' {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    close_paren = Some(i);
                    break;
                }
            }
            i += 1;
        }
        let Some(close_idx) = close_paren else {
            continue;
        };
        let body = &sql_text[open_paren + 1..close_idx];
        let segments: Vec<&str> = name_match.as_str().split('.').collect();
        let table_name = unquote_ident(segments.last().copied().unwrap_or(""));
        let schema_name = if segments.len() > 1 {
            unquote_ident(segments[0])
        } else {
            "public".to_owned()
        };

        let mut primary_keys = BTreeSet::new();
        let mut columns = Vec::new();
        for raw_part in split_top_level_commas(body) {
            let cleaned: String = raw_part
                .lines()
                .map(|line| line.split("--").next().unwrap_or("").trim())
                .filter(|line| !line.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            if cleaned.is_empty() {
                continue;
            }
            if let Some(pk) = pk_re.captures(&cleaned) {
                for k in pk[1].split(',') {
                    primary_keys.insert(unquote_ident(k).to_ascii_lowercase());
                }
                continue;
            }
            if constraint_re.is_match(&cleaned) {
                continue;
            }
            let Some(cm) = col_re.captures(&cleaned) else {
                continue;
            };
            let col_name = unquote_ident(&cm[1]);
            let rest = cm[2].trim();
            let mut tokens = rest.split_whitespace();
            let data_type = tokens.next().unwrap_or("text").to_owned();
            let is_pk = pk_inline_re.is_match(rest);
            let is_not_null = is_pk || not_null_re.is_match(rest);
            let default_value = default_re.captures(rest).map(|d| d[1].to_owned());
            columns.push(ColumnSchema {
                name: col_name,
                data_type,
                nullable: !is_not_null,
                primary_key: is_pk,
                default_value,
                stats: None,
            });
        }

        for col in &mut columns {
            if primary_keys.contains(&col.name.to_ascii_lowercase()) {
                col.primary_key = true;
                col.nullable = false;
            }
        }

        tables.push(TableSchema {
            name: table_name,
            schema_name,
            kind: "table".to_owned(),
            row_count: None,
            columns,
        });
    }

    let dump_format = if has_pgdump_magic(sql_text.as_bytes()) {
        "custom-archive"
    } else if !tables.is_empty()
        || sql_text
            .to_ascii_lowercase()
            .contains("postgresql database dump")
    {
        "plain-sql"
    } else {
        "unknown"
    };
    let default_schema = tables
        .first()
        .map(|t| t.schema_name.clone())
        .unwrap_or_else(|| "public".to_owned());

    PostgresSnapshot {
        document_id: document_id.to_owned(),
        filename: filename.to_owned(),
        dump_format: dump_format.to_owned(),
        pg_version,
        default_schema,
        tables,
        rows_by_table: BTreeMap::new(),
    }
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
        if ch == b'\\' {
            return Err(PackageError::new(
                "readonly_violation",
                "psql backslash meta-commands are not allowed",
            ));
        }
        if ch == b'$' {
            return Err(PackageError::new(
                "readonly_violation",
                "Dollar-quoted blocks and parameter tokens are not allowed",
            ));
        }
        if ch == b'"' {
            i += 1;
            let mut ident = String::new();
            let mut closed = false;
            while i < bytes.len() {
                let qch = bytes[i];
                if qch == b'"' && bytes.get(i + 1).copied() == Some(b'"') {
                    ident.push('"');
                    i += 2;
                    continue;
                }
                if qch == b'"' {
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
                    format!("Disallowed PostgreSQL function: {ident}"),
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
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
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
    let body = &rest[trimmed_start + kw.len()..];
    let body_lower = body.to_ascii_lowercase();
    let mut end = body.len();
    for stop in stops {
        if let Some(pos) = find_keyword_outside_quotes(&body_lower, stop) {
            end = end.min(pos);
        }
    }
    (Some(body[..end].trim()), body[end..].trim())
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

fn eval_predicate(row: &[Value], columns: &[String], pred: &str) -> Result<bool, PackageError> {
    let lower = pred.to_ascii_lowercase();
    if let Some(pos) = lower.find(" is not null") {
        let col = unquote_ident(&pred[..pos]);
        let idx = columns
            .iter()
            .position(|c| c.eq_ignore_ascii_case(&col))
            .ok_or_else(|| PackageError::new("unknown_column", format!("Unknown column: {col}")))?;
        return Ok(!row.get(idx).unwrap_or(&Value::Null).is_null());
    }
    if let Some(pos) = lower.find(" is null") {
        let col = unquote_ident(&pred[..pos]);
        let idx = columns
            .iter()
            .position(|c| c.eq_ignore_ascii_case(&col))
            .ok_or_else(|| PackageError::new("unknown_column", format!("Unknown column: {col}")))?;
        return Ok(row.get(idx).unwrap_or(&Value::Null).is_null());
    }
    for op in ["!=", "<>", "<=", ">=", "=", "<", ">"] {
        if let Some(pos) = pred.find(op) {
            let col = unquote_ident(&pred[..pos]);
            let rhs = parse_literal(pred[pos + op.len()..].trim());
            let idx = columns
                .iter()
                .position(|c| c.eq_ignore_ascii_case(&col))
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

    let mut working = rows.to_vec();
    if let Some(w) = where_clause {
        let mut filtered = Vec::new();
        for row in working {
            let mut keep = true;
            for pred in w.split(" AND ").flat_map(|s| s.split(" and ")) {
                let pred = pred.trim();
                if !pred.is_empty() && !eval_predicate(&row, columns, pred)? {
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
        let col_name = unquote_ident(col_raw);
        let col_idx = columns
            .iter()
            .position(|c| c.eq_ignore_ascii_case(&col_name))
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

    let (out_cols, out_rows) = if proj_raw == "*" {
        (columns.to_vec(), working)
    } else {
        let mut indices = Vec::new();
        let mut names = Vec::new();
        for item in split_top_level_commas(proj_raw) {
            let (col_part, alias_part) = if let Some(pos) = item.to_ascii_lowercase().find(" as ") {
                (item[..pos].trim(), Some(item[pos + 4..].trim()))
            } else {
                (item.as_str(), None)
            };
            let col_name = unquote_ident(col_part);
            let idx = columns
                .iter()
                .position(|c| c.eq_ignore_ascii_case(&col_name))
                .ok_or_else(|| {
                    PackageError::new("unknown_column", format!("Unknown column: {col_name}"))
                })?;
            indices.push(idx);
            names.push(
                alias_part
                    .map(unquote_ident)
                    .unwrap_or_else(|| columns[idx].clone()),
            );
        }
        let projected = working
            .into_iter()
            .map(|row| {
                indices
                    .iter()
                    .map(|idx| row.get(*idx).cloned().unwrap_or(Value::Null))
                    .collect()
            })
            .collect();
        (names, projected)
    };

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

fn extract_from_table(sql: &str) -> Option<String> {
    let lower = sql.to_ascii_lowercase();
    let pos = find_keyword_outside_quotes(&lower, "from")?;
    let raw = sql[pos + 4..].split_whitespace().next()?;
    let last = raw.rsplit('.').next().unwrap_or(raw);
    let cleaned = unquote_ident(last);
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned)
    }
}

pub struct PostgresViewer;

impl PostgresViewer {
    pub fn tool_list_tables<H: PostgresViewerHost>(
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
                "format": "postgres",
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
                    "schemaName": tbl.schema_name,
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
                "format": "postgres",
                "documentId": document_id,
                "filename": snapshot.filename,
                "dumpFormat": snapshot.dump_format,
                "pgVersion": snapshot.pg_version,
                "defaultSchema": snapshot.default_schema,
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

    pub fn tool_describe_table<H: PostgresViewerHost>(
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
                "format": "postgres",
                "documentId": document_id,
                "readOnly": true,
                "table": table_name
            }));
        };
        let short_name = table_name.rsplit('.').next().unwrap_or(table_name);
        let Some(table) = snapshot
            .tables
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case(short_name))
        else {
            return Ok(json!({
                "status": "not_found",
                "format": "postgres",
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
            "format": "postgres",
            "documentId": document_id,
            "filename": snapshot.filename,
            "dumpFormat": snapshot.dump_format,
            "pgVersion": snapshot.pg_version,
            "schemaName": table.schema_name,
            "readOnly": true,
            "table": table.name,
            "kind": table.kind,
            "rowCount": table.row_count,
            "columns": columns
        }))
    }

    pub fn tool_run_select<H: PostgresViewerHost>(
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
                "format": "postgres",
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
                "Only simple SELECT queries are supported on dump snapshots",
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
        let total = out_rows.len();
        let mut selected: Vec<Vec<Value>> = out_rows
            .into_iter()
            .skip(eff_offset)
            .take(eff_limit)
            .collect();
        let mut truncated_by_bytes = false;

        loop {
            let envelope = json!({
                "status": if selected.is_empty() { "empty" } else { "ok" },
                "format": "postgres",
                "documentId": document_id,
                "readOnly": true,
                "sql": sql,
                "columns": out_cols,
                "rows": selected,
                "totalMatchedRows": total,
                "returnedRows": selected.len(),
                "limit": eff_limit,
                "offset": eff_offset,
                "hasMore": eff_offset + selected.len() < total,
                "truncatedByBytes": truncated_by_bytes,
            });
            let size = serde_json::to_vec(&envelope).map(|v| v.len()).unwrap_or(0);
            if size <= MAX_PAYLOAD_BYTES || selected.is_empty() {
                return Ok(envelope);
            }
            selected.pop();
            truncated_by_bytes = true;
        }
    }
}

//! Defense-in-depth secret redaction for `rox.agent-session-inspector`.

use serde_json::{Map, Value};

/// Replacement marker shown in redacted UI & JSON export.
pub const HIDDEN: &str = "[hidden]";

const STRIPPED_KEYS: &[&str] = &[
    "rawinput",
    "rawoutput",
    "_meta",
    "headers",
    "authorization",
    "env",
    "environment",
    "cookie",
    "set-cookie",
];

const SECRET_PREFIXES: &[&str] = &[
    "SECRET-MARKER-",
    "rox_test_secret_",
    "mhns_",
    "sk-ant-",
    "sk-",
    "ghp_",
    "gho_",
    "github_pat_",
    "xoxb-",
    "xoxp-",
    "AKIA",
    "ASIA",
];

const SECRET_KEY_HINTS: &[&str] = &[
    "TOKEN",
    "SECRET",
    "PASSWORD",
    "PASSWD",
    "API_KEY",
    "APIKEY",
    "AUTHORIZATION",
    "CREDENTIAL",
];

/// Recursively strips forbidden structural keys (`rawInput`, `rawOutput`, `_meta`,
/// `headers`, `authorization`, `env`) and scrubs string leaves.
pub fn strip_forbidden_fields(value: &Value) -> (Value, usize) {
    match value {
        Value::String(s) => {
            let (clean, count) = redact_text(s);
            (Value::String(clean), count)
        }
        Value::Array(items) => {
            let mut total = 0;
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                let (v, c) = strip_forbidden_fields(item);
                total += c;
                out.push(v);
            }
            (Value::Array(out), total)
        }
        Value::Object(map) => {
            let mut total = 0;
            let mut out = Map::new();
            for (k, v) in map {
                if STRIPPED_KEYS
                    .iter()
                    .any(|forbidden| forbidden.eq_ignore_ascii_case(k))
                {
                    total += 1;
                    continue;
                }
                let (clean_v, c) = strip_forbidden_fields(v);
                total += c;
                out.insert(k.clone(), clean_v);
            }
            (Value::Object(out), total)
        }
        other => (other.clone(), 0),
    }
}

/// Scrubs secret markers, keys, tokens, PEM blocks, JWTs, URL secrets, and
/// `KEY=VALUE` credentials, returning `(redacted_text, redaction_count)`.
pub fn redact_text(input: &str) -> (String, usize) {
    if input.is_empty() {
        return (String::new(), 0);
    }
    let mut redactions = 0;
    let mut out = String::with_capacity(input.len());
    let mut prev_bearer = false;

    for chunk in split_ws(input) {
        if chunk.chars().all(char::is_whitespace) {
            out.push_str(chunk);
            continue;
        }
        if prev_bearer {
            out.push_str(HIDDEN);
            redactions += 1;
            prev_bearer = false;
            continue;
        }
        if chunk.eq_ignore_ascii_case("Bearer") {
            out.push_str(chunk);
            prev_bearer = true;
            continue;
        }
        let (clean, hit) = scrub_word(chunk);
        redactions += hit;
        out.push_str(&clean);
    }
    (out, redactions)
}

fn split_ws(input: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut last_ws: Option<bool> = None;
    for (idx, ch) in input.char_indices() {
        let ws = ch.is_whitespace();
        if let Some(prev) = last_ws
            && prev != ws
        {
            parts.push(&input[start..idx]);
            start = idx;
        }
        last_ws = Some(ws);
    }
    if start < input.len() {
        parts.push(&input[start..]);
    }
    parts
}

fn scrub_word(word: &str) -> (String, usize) {
    let trimmed =
        word.trim_matches(|c: char| matches!(c, '"' | '\'' | ',' | ';' | ')' | '}' | ']'));
    let start = word.find(trimmed).unwrap_or(0);
    let prefix = &word[..start];
    let suffix = &word[start + trimmed.len()..];
    if trimmed.is_empty() {
        return (word.to_owned(), 0);
    }

    if let Some((k, sep, v)) = split_kv(trimmed)
        && (key_is_secret(k) || value_is_secret(v))
    {
        return (format!("{prefix}{k}{sep}{HIDDEN}{suffix}"), 1);
    }
    if value_is_secret(trimmed) {
        return (format!("{prefix}{HIDDEN}{suffix}"), 1);
    }
    (word.to_owned(), 0)
}

fn split_kv(s: &str) -> Option<(&str, char, &str)> {
    let eq = s.find('=');
    let colon = s.find(':');
    let (idx, sep) = match (eq, colon) {
        (Some(e), Some(c)) if e < c => (e, '='),
        (Some(e), None) => (e, '='),
        (None, Some(c)) => (c, ':'),
        (Some(_), Some(c)) => (c, ':'),
        (None, None) => return None,
    };
    let k = &s[..idx];
    let v = &s[idx + 1..];
    if k.is_empty() || v.is_empty() {
        None
    } else {
        Some((k, sep, v))
    }
}

fn key_is_secret(key: &str) -> bool {
    let upper = key.to_ascii_uppercase();
    SECRET_KEY_HINTS.iter().any(|h| upper.contains(h))
}

fn value_is_secret(val: &str) -> bool {
    if SECRET_PREFIXES.iter().any(|p| val.contains(p)) {
        return true;
    }
    if val.starts_with("eyJ") && val.split('.').count() == 3 {
        return true;
    }
    if val.len() >= 32
        && val
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'+' | b'/'))
        && shannon_entropy(val) > 4.0
    {
        return true;
    }
    false
}

fn shannon_entropy(s: &str) -> f64 {
    let mut counts = [0u32; 128];
    for b in s.bytes() {
        if (b as usize) < counts.len() {
            counts[b as usize] += 1;
        }
    }
    let len = s.len() as f64;
    let mut entropy = 0.0;
    for &c in &counts {
        if c > 0 {
            let p = f64::from(c) / len;
            entropy -= p * p.log2();
        }
    }
    entropy
}

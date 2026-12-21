//! Secret scrubber for `rox.agent-traces` (Contract v0.1 §19 defense-in-depth).
//! Pure Rust implementation with zero external regex crate dependency so it
//! compiles offline in any workspace without adding crate dependencies.

/// Replacement token guaranteed to appear in scrubbed output.
pub const REDACTED: &str = "[redacted]";

const SECRET_PREFIXES: &[&str] = &[
    "rox_test_secret_",
    "SECRET-MARKER-",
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

/// Scrubs credentials, bearer tokens, PEM blocks, KEY=VALUE assignments, URL
/// query secrets, and test secret markers, replacing each secret value with
/// `[redacted]`.
pub fn scrub_text(input: &str) -> String {
    if input.is_empty() {
        return String::new();
    }
    let without_pem = scrub_pem_blocks(input);
    let mut out = String::with_capacity(without_pem.len());
    let mut prev_was_bearer = false;

    for chunk in split_preserving_whitespace(&without_pem) {
        if chunk.chars().all(char::is_whitespace) {
            out.push_str(chunk);
            continue;
        }
        if prev_was_bearer {
            out.push_str(REDACTED);
            prev_was_bearer = false;
            continue;
        }
        if chunk.eq_ignore_ascii_case("Bearer") {
            out.push_str(chunk);
            prev_was_bearer = true;
            continue;
        }
        out.push_str(&scrub_token(chunk));
    }
    out
}

fn scrub_pem_blocks(input: &str) -> String {
    let mut rest = input;
    let mut out = String::with_capacity(input.len());
    while let Some(start) = rest.find("-----BEGIN ") {
        out.push_str(&rest[..start]);
        let after_start = &rest[start..];
        if let Some(end_idx) = after_start.find("PRIVATE KEY-----") {
            let tail = &after_start[end_idx + "PRIVATE KEY-----".len()..];
            if let Some(close_start) = tail.find("-----END ")
                && let Some(close_end) = tail[close_start..].find("-----")
            {
                let after_close_label = &tail[close_start + close_end + 5..];
                if let Some(final_dashes) = after_close_label.find("-----") {
                    out.push_str(REDACTED);
                    rest = &after_close_label[final_dashes + 5..];
                    continue;
                }
            }
        }
        out.push_str("-----BEGIN ");
        rest = &rest[start + "-----BEGIN ".len()..];
    }
    out.push_str(rest);
    out
}

fn split_preserving_whitespace(input: &str) -> Vec<&str> {
    let mut result = Vec::new();
    let mut start = 0;
    let mut in_ws: Option<bool> = None;
    for (idx, ch) in input.char_indices() {
        let ws = ch.is_whitespace();
        if let Some(prev) = in_ws
            && prev != ws
        {
            result.push(&input[start..idx]);
            start = idx;
        }
        in_ws = Some(ws);
    }
    if start < input.len() {
        result.push(&input[start..]);
    }
    result
}

fn scrub_token(token: &str) -> String {
    // Strip surrounding quotes/punctuation while keeping them intact around replacement.
    let trimmed = token.trim_matches(|c: char| matches!(c, '"' | '\'' | ',' | ';' | ')' | '}'));
    let prefix_len = token.find(trimmed).unwrap_or(0);
    let prefix = &token[..prefix_len];
    let suffix = &token[prefix_len + trimmed.len()..];

    if trimmed.is_empty() {
        return token.to_owned();
    }

    // Check URL userinfo & query params.
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return format!("{prefix}{}{suffix}", scrub_url(trimmed));
    }

    // Check KEY=VALUE or KEY:VALUE assignments.
    if let Some((k, sep, v)) = split_assignment(trimmed)
        && (key_looks_secret(k) || value_looks_secret(v))
    {
        return format!("{prefix}{k}{sep}{REDACTED}{suffix}");
    }

    // Direct secret token or JWT or high-entropy string.
    if value_looks_secret(trimmed) {
        return format!("{prefix}{REDACTED}{suffix}");
    }

    token.to_owned()
}

fn split_assignment(token: &str) -> Option<(&str, char, &str)> {
    let eq = token.find('=');
    let colon = token.find(':');
    let (idx, sep) = match (eq, colon) {
        (Some(e), Some(c)) if e < c => (e, '='),
        (Some(e), None) => (e, '='),
        (None, Some(c)) => (c, ':'),
        (Some(_), Some(c)) => (c, ':'),
        (None, None) => return None,
    };
    let key = &token[..idx];
    let val = &token[idx + 1..];
    if key.is_empty() || val.is_empty() {
        return None;
    }
    Some((key, sep, val))
}

fn key_looks_secret(key: &str) -> bool {
    let upper = key.to_ascii_uppercase();
    SECRET_KEY_HINTS.iter().any(|hint| upper.contains(hint))
}

fn value_looks_secret(val: &str) -> bool {
    if SECRET_PREFIXES.iter().any(|p| val.starts_with(p)) {
        return true;
    }
    // JWT: 3 dot-separated segments starting with eyJ.
    if val.starts_with("eyJ") && val.split('.').count() == 3 {
        return true;
    }
    // High-entropy token (>= 32 token chars with Shannon entropy > 4.0 bits/char).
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

fn scrub_url(url: &str) -> String {
    let mut result = url.to_owned();
    if let Some(scheme_end) = result.find("://") {
        let rest = &result[scheme_end + 3..];
        if let Some(at) = rest.find('@') {
            let authority_prefix = &rest[..at];
            if authority_prefix.contains(':') && !authority_prefix.contains('/') {
                let mut rebuilt = String::new();
                rebuilt.push_str(&result[..scheme_end + 3]);
                rebuilt.push_str(REDACTED);
                rebuilt.push_str(&rest[at..]);
                result = rebuilt;
            }
        }
    }
    if let Some(q_idx) = result.find('?') {
        let base = &result[..=q_idx];
        let query = &result[q_idx + 1..];
        let parts: Vec<String> = query
            .split('&')
            .map(|pair| {
                if let Some((k, v)) = pair.split_once('=')
                    && (matches!(
                        k.to_ascii_lowercase().as_str(),
                        "token" | "key" | "api_key" | "secret" | "password" | "sig" | "code"
                    ) || value_looks_secret(v))
                {
                    format!("{k}={REDACTED}")
                } else {
                    pair.to_owned()
                }
            })
            .collect();
        return format!("{base}{}", parts.join("&"));
    }
    result
}

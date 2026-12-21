//! Credential & secret scrubbing for `rox.session-handoff` (B15).
//! Never lets API keys, Bearer tokens, passwords or test secrets enter a handoff document.

use super::document::{ExcludedItem, ExclusionReason};

const ENV_KEY_PREFIXES: &[&str] = &[
    "API_KEY=",
    "SECRET_KEY=",
    "ACCESS_TOKEN=",
    "AUTH_TOKEN=",
    "TOKEN=",
    "PASSWORD=",
    "PRIVATE_KEY=",
    "DATABASE_URL=",
];

const TOKEN_PREFIXES: &[&str] = &[
    "rox_test_secret_",
    "sk-",
    "ghp_",
    "gho_",
    "github_pat_",
    "glpat-",
    "xoxb-",
    "xoxp-",
    "Bearer ",
];

/// Scrubs credentials from `text`, returning the sanitized text and excluded markers.
pub fn scrub_credentials(text: &str, turn_number: u32) -> (String, Vec<ExcludedItem>) {
    let mut excluded = Vec::new();
    let mut out_lines = Vec::new();

    for line in text.lines() {
        let mut sanitized = line.to_owned();
        let mut matched_here = false;

        for prefix in ENV_KEY_PREFIXES {
            if let Some(pos) = find_ascii_case_insensitive(&sanitized, prefix) {
                let value_start = pos + prefix.len();
                let value_end = sanitized[value_start..]
                    .find(|c: char| c.is_whitespace() || c == '\'' || c == '"' || c == ';')
                    .map(|off| value_start + off)
                    .unwrap_or(sanitized.len());
                if value_end > value_start {
                    sanitized.replace_range(value_start..value_end, "[redacted]");
                    matched_here = true;
                }
            }
        }

        for prefix in TOKEN_PREFIXES {
            while let Some(pos) = sanitized.find(prefix) {
                let end = sanitized[pos..]
                    .find(|c: char| {
                        c.is_whitespace() || c == '\'' || c == '"' || c == ',' || c == ')'
                    })
                    .map(|off| pos + off)
                    .unwrap_or(sanitized.len());
                sanitized.replace_range(pos..end, "[redacted]");
                matched_here = true;
            }
        }

        if matched_here {
            excluded.push(ExcludedItem {
                kind: "credential".to_owned(),
                label: format!("turn-{turn_number}"),
                reason: ExclusionReason::Credential,
            });
        }
        out_lines.push(sanitized);
    }

    (out_lines.join("\n"), excluded)
}

fn find_ascii_case_insensitive(haystack: &str, needle: &str) -> Option<usize> {
    let h = haystack.to_ascii_lowercase();
    let n = needle.to_ascii_lowercase();
    h.find(&n)
}

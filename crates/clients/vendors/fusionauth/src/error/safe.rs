//! What may be logged, or kept in an error, about a provider's answer.
//!
//! A body can carry tokens, one-time codes and email addresses, and so can the
//! text of an error that quotes it. Only codes with a known shape get through.

use std::error::Error;

use serde_json::Value;

#[cfg(test)]
mod test;

/// Codes kept from one body.
const MAX_CODES: usize = 5;
const MAX_CODE_LENGTH: usize = 80;

/// The machine-readable codes in a provider's error body, space separated:
/// FusionAuth's `fieldErrors` and `generalErrors` codes, OAuth's `error`, and
/// the finer `error_reason` (FusionAuth) or `error_subtype` (Google). Empty when
/// there are none.
pub(crate) fn error_codes(body: &str) -> String {
    let Ok(body) = serde_json::from_str::<Value>(body) else {
        return String::new();
    };
    let errors = body["fieldErrors"]
        .as_object()
        .into_iter()
        .flat_map(|fields| fields.values())
        .chain([&body["generalErrors"]])
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(|error| error["code"].as_str())
        .filter(|code| is_fusionauth_code(code));
    let oauth = ["error", "error_reason", "error_subtype"]
        .into_iter()
        .filter_map(|key| body[key].as_str())
        .filter(|code| is_oauth_code(code));
    errors
        .chain(oauth)
        .take(MAX_CODES)
        .collect::<Vec<_>>()
        .join(" ")
}

/// A message for a refused request: what failed, the status and the codes.
pub(crate) fn refusal(what: &str, status: reqwest::StatusCode, codes: &str) -> String {
    if codes.is_empty() {
        format!("{what}: status {status}")
    } else {
        format!("{what}: status {status}, {codes}")
    }
}

/// Why a request got no usable answer. Leaves out the URL, whose query can hold
/// an email address, and a JSON error's text, which quotes the value it met.
pub(crate) fn request_failure(error: &reqwest::Error) -> String {
    let mut reason = if error.is_timeout() {
        "timed out"
    } else if error.is_connect() {
        "could not connect"
    } else if error.is_decode() {
        "unreadable answer"
    } else {
        "request failed"
    }
    .to_owned();
    let mut source = error.source();
    while let Some(cause) = source {
        reason.push_str(": ");
        if let Some(json) = cause.downcast_ref::<serde_json::Error>() {
            reason.push_str(&json_failure(json));
            break;
        }
        reason.push_str(&cause.to_string());
        source = cause.source();
    }
    reason
}

/// Where and how JSON could not be read, without the value that was there.
pub(crate) fn json_failure(error: &serde_json::Error) -> String {
    let kind = error.classify();
    // A value that was already parsed has no position.
    if error.line() == 0 {
        return format!("{kind:?} error in JSON");
    }
    let (line, column) = (error.line(), error.column());
    format!("{kind:?} error in JSON at line {line} column {column}")
}

/// A FusionAuth code, such as `[duplicate]user.email`.
fn is_fusionauth_code(code: &str) -> bool {
    let Some((kind, field)) = code.strip_prefix('[').and_then(|code| code.split_once(']')) else {
        return false;
    };
    code.len() <= MAX_CODE_LENGTH
        && !kind.is_empty()
        && kind.bytes().all(|byte| byte.is_ascii_alphabetic())
        && field
            .bytes()
            .all(|byte| byte.is_ascii_alphabetic() || matches!(byte, b'.' | b'_'))
}

/// An OAuth error code or FusionAuth reason, such as `invalid_grant`.
pub(crate) fn is_oauth_code(code: &str) -> bool {
    !code.is_empty()
        && code.len() <= MAX_CODE_LENGTH
        && code
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
}

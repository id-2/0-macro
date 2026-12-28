//! Keeps email addresses out of PostHog.
//!
//! A user id is `macro|<email>`. Every id and address in an event is replaced
//! with the SHA-256 of the user id, the value the web app's `personId.ts` and
//! the traces' `hashed_emails` give, so one person keeps one id.

use std::{borrow::Cow, sync::LazyLock};

use regex::{Captures, Regex};
use serde_json::Value;
use sha2::{Digest as _, Sha256};

#[cfg(test)]
mod test;

/// The second form needs a letters-first last label, so `pkg@1.2.3` is not an
/// address.
static EMAIL: LazyLock<Regex> = LazyLock::new(|| {
    let local = r#"(?:%2B|[^\s|<>"'`,;:()\[\]{}=/\\@&?\#%])+"#;
    let label = r"[\p{L}\p{N}_-]+";
    Regex::new(&format!(
        r"(?xi)
        (?P<prefix>macro|rox) (?:\||%7C)
          (?P<id_local>{local}) (?:@|%40) (?P<id_domain>{label}(?:\.{label})*)
        | (?P<local>{local}) (?:@|%40) (?P<domain>(?:{label}\.)+\p{{L}}[\p{{L}}\p{{N}}-]+)"
    ))
    .expect("the email pattern is valid")
});

/// Replaces every user id and email address in `text` with the person id.
pub(super) fn hash_emails(text: &str) -> Cow<'_, str> {
    if !text.contains('@') && !text.contains("%40") {
        return Cow::Borrowed(text);
    }
    EMAIL.replace_all(text, |found: &Captures<'_>| {
        let part = |name| found.name(name).map_or("", |part| part.as_str());
        let prefix = match part("prefix") {
            "" => "macro",
            prefix => prefix,
        };
        // Only one alternative matched, so the other's parts are empty.
        let user_id = format!(
            "{prefix}|{}{}@{}{}",
            part("id_local"),
            part("local"),
            part("id_domain"),
            part("domain"),
        )
        .to_lowercase()
        .replace("%2b", "+");
        hex::encode(Sha256::digest(user_id))
    })
}

/// Applies [`hash_emails`] to every string in `value`, at any depth.
pub(super) fn hash_emails_in(value: &mut Value) {
    match value {
        Value::String(text) => {
            if let Cow::Owned(hashed) = hash_emails(text) {
                *text = hashed;
            }
        }
        Value::Array(items) => items.iter_mut().for_each(hash_emails_in),
        Value::Object(fields) => fields.values_mut().for_each(hash_emails_in),
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

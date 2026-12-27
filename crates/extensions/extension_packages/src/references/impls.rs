use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fmt;
use std::net::Ipv6Addr;

/// Canonical package id matching `rox-extension.json`.
pub const PACKAGE_ID: &str = "rox.references";
/// Declared server handler name for `add`.
pub const HANDLER_ADD: &str = "toolAdd";
/// Declared server handler name for `pin`.
pub const HANDLER_PIN: &str = "toolPin";
/// Declared server handler name for `list`.
pub const HANDLER_LIST: &str = "toolList";

pub const MAX_URL_BYTES: usize = 2048;
pub const MAX_TITLE_BYTES: usize = 120;
pub const MAX_NOTE_BYTES: usize = 1000;
pub const MAX_TAGS: usize = 12;
pub const MAX_TAG_BYTES: usize = 48;
pub const MAX_LIST_LIMIT: usize = 100;

/// One visual reference item stored in the moodboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceItem {
    pub id: String,
    pub title: String,
    pub image_url: String,
    pub note: String,
    pub tags: Vec<String>,
    pub pinned: bool,
    pub target_id: Option<String>,
    pub created_at: String,
}

/// Validation or lookup error returned by `rox.references` handlers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReferencesError {
    InvalidInput(String),
    UnsafeUrl(String),
    NotFound(String),
}

impl fmt::Display for ReferencesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(msg) => write!(f, "invalid input: {msg}"),
            Self::UnsafeUrl(reason) => write!(f, "unsafe image url: {reason}"),
            Self::NotFound(id) => write!(f, "reference not found: {id}"),
        }
    }
}

impl std::error::Error for ReferencesError {}

fn has_control_chars(value: &str) -> bool {
    value.chars().any(|ch| ch.is_control())
}

fn parse_ipv4_part(part: &str) -> Option<u32> {
    if part.is_empty() {
        return None;
    }
    if let Some(hex) = part.strip_prefix("0x").or_else(|| part.strip_prefix("0X")) {
        if hex.is_empty() || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        return u32::from_str_radix(hex, 16).ok();
    }
    if part.len() > 1 && part.starts_with('0') && part.chars().all(|c| ('0'..='7').contains(&c)) {
        return u32::from_str_radix(part, 8).ok();
    }
    if part.chars().all(|c| c.is_ascii_digit()) {
        return part.parse::<u32>().ok();
    }
    None
}

fn parse_ipv4_octets(host: &str) -> Option<[u8; 4]> {
    let parts: Vec<&str> = host.split('.').collect();
    if parts.len() == 1 {
        let single = parse_ipv4_part(parts[0])?;
        return Some(single.to_be_bytes());
    }
    if parts.len() != 4 {
        return None;
    }
    let mut octets = [0u8; 4];
    for (idx, part) in parts.iter().enumerate() {
        let val = parse_ipv4_part(part)?;
        if val > 255 {
            return None;
        }
        octets[idx] = val as u8;
    }
    Some(octets)
}

fn is_blocked_ipv4(octets: [u8; 4]) -> bool {
    let [a, b, c, _] = octets;
    a == 0
        || a == 10
        || a == 127
        || (a == 100 && (64..=127).contains(&b))
        || (a == 169 && b == 254)
        || (a == 172 && (16..=31).contains(&b))
        || (a == 192 && b == 168)
        || (a == 192 && b == 0 && (c == 0 || c == 2))
        || (a == 198 && (b == 18 || b == 19))
        || a >= 224
}

fn is_blocked_ipv6(host: &str) -> bool {
    let bare = host
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(host);
    let clean = bare.split('%').next().unwrap_or_default();
    let Ok(addr) = clean.parse::<Ipv6Addr>() else {
        return true;
    };
    if addr.is_loopback() || addr.is_unspecified() || addr.is_multicast() {
        return true;
    }
    let segs = addr.segments();
    // fe80::/10 link-local, fc00::/7 unique local
    if (segs[0] & 0xffc0) == 0xfe80 || (segs[0] & 0xfe00) == 0xfc00 {
        return true;
    }
    if let Some(mapped) = addr.to_ipv4_mapped() {
        return is_blocked_ipv4(mapped.octets());
    }
    if let Some(compat) = addr.to_ipv4() {
        return is_blocked_ipv4(compat.octets());
    }
    false
}

fn is_blocked_host(host: &str) -> bool {
    let lower = host.trim_end_matches('.').to_ascii_lowercase();
    if lower.is_empty() {
        return true;
    }
    if lower == "localhost"
        || lower.ends_with(".localhost")
        || lower.ends_with(".local")
        || lower.ends_with(".internal")
        || lower == "metadata.google.internal"
        || lower == "metadata"
        || lower == "instance-data"
    {
        return true;
    }
    if lower.starts_with('[') || lower.contains(':') {
        return is_blocked_ipv6(&lower);
    }
    if let Some(octets) = parse_ipv4_octets(&lower) {
        return is_blocked_ipv4(octets);
    }
    false
}

/// Strictly validate that `raw` is a public `https://` URL.
/// Rejects `http://`, `javascript:`, `data:`, `file:`, `ftp:`, `blob:`,
/// protocol-relative URLs, userinfo, loopback, RFC1918 private networks,
/// link-local/metadata hosts, IPv6 local/mapped-private addresses, and
/// integer/hex/octal IP encodings.
pub fn validate_https_image_url(raw: &str) -> Result<String, ReferencesError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_URL_BYTES {
        return Err(ReferencesError::UnsafeUrl("invalid length".to_owned()));
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(ReferencesError::UnsafeUrl(
            "contains whitespace or control characters".to_owned(),
        ));
    }
    let lower = trimmed.to_ascii_lowercase();
    let Some(after_scheme) = lower.strip_prefix("https://") else {
        return Err(ReferencesError::UnsafeUrl(
            "only https:// URLs are permitted".to_owned(),
        ));
    };
    let rest = &trimmed[8..8 + after_scheme.len()];
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.is_empty() || authority.contains('@') {
        return Err(ReferencesError::UnsafeUrl(
            "invalid authority or userinfo present".to_owned(),
        ));
    }
    let host = if authority.starts_with('[') {
        let Some(end) = authority.find(']') else {
            return Err(ReferencesError::UnsafeUrl(
                "invalid IPv6 literal".to_owned(),
            ));
        };
        let after = &authority[end + 1..];
        if !after.is_empty() && !after.starts_with(':') {
            return Err(ReferencesError::UnsafeUrl("invalid IPv6 port".to_owned()));
        }
        &authority[..=end]
    } else {
        authority.split(':').next().unwrap_or_default()
    };
    if host.is_empty() || is_blocked_host(host) {
        return Err(ReferencesError::UnsafeUrl(
            "private, loopback, or metadata host blocked".to_owned(),
        ));
    }
    if let Some(port_part) = authority
        .strip_prefix(host)
        .and_then(|tail| tail.strip_prefix(':'))
        && (port_part.is_empty() || port_part.parse::<u16>().is_err())
    {
        return Err(ReferencesError::UnsafeUrl("invalid port".to_owned()));
    }
    Ok(trimmed.to_owned())
}

fn normalize_tags(value: Option<&Value>) -> Result<Vec<String>, ReferencesError> {
    let Some(val) = value else {
        return Ok(Vec::new());
    };
    let arr = val
        .as_array()
        .ok_or_else(|| ReferencesError::InvalidInput("tags must be an array".to_owned()))?;
    let mut out = Vec::new();
    for entry in arr.iter().take(MAX_TAGS) {
        let tag = entry
            .as_str()
            .ok_or_else(|| ReferencesError::InvalidInput("tag must be a string".to_owned()))?
            .trim()
            .to_ascii_lowercase();
        if tag.is_empty() || tag.len() > MAX_TAG_BYTES || has_control_chars(&tag) {
            continue;
        }
        if !out.contains(&tag) {
            out.push(tag);
        }
    }
    Ok(out)
}

/// Add a new validated visual reference (`toolAdd`).
pub fn tool_add(
    items: &mut Vec<ReferenceItem>,
    input: &Value,
    id: &str,
    now: &str,
) -> Result<Value, ReferencesError> {
    let title = input
        .get("title")
        .and_then(Value::as_str)
        .ok_or_else(|| ReferencesError::InvalidInput("missing title".to_owned()))?
        .trim();
    if title.is_empty() || title.len() > MAX_TITLE_BYTES || has_control_chars(title) {
        return Err(ReferencesError::InvalidInput(
            "title must be 1 to 120 printable bytes".to_owned(),
        ));
    }
    let raw_url = input
        .get("imageUrl")
        .and_then(Value::as_str)
        .ok_or_else(|| ReferencesError::InvalidInput("missing imageUrl".to_owned()))?;
    let image_url = validate_https_image_url(raw_url)?;
    let note = match input.get("note").and_then(Value::as_str) {
        Some(text) => {
            let trimmed = text.trim();
            if trimmed.len() > MAX_NOTE_BYTES || has_control_chars(trimmed) {
                return Err(ReferencesError::InvalidInput(
                    "note must be at most 1000 printable bytes".to_owned(),
                ));
            }
            trimmed.to_owned()
        }
        None => String::new(),
    };
    let tags = normalize_tags(input.get("tags"))?;
    let pinned = input
        .get("pinned")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let target_id = input
        .get("targetId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 128 && !has_control_chars(s))
        .map(str::to_owned);

    let item = ReferenceItem {
        id: id.to_owned(),
        title: title.to_owned(),
        image_url,
        note,
        tags,
        pinned,
        target_id,
        created_at: now.to_owned(),
    };
    items.push(item.clone());
    Ok(json!({ "reference": item }))
}

/// Pin or unpin an existing visual reference (`toolPin`).
pub fn tool_pin(items: &mut [ReferenceItem], input: &Value) -> Result<Value, ReferencesError> {
    let id = input
        .get("referenceId")
        .and_then(Value::as_str)
        .ok_or_else(|| ReferencesError::InvalidInput("missing referenceId".to_owned()))?
        .trim();
    let pinned = input
        .get("pinned")
        .and_then(Value::as_bool)
        .ok_or_else(|| ReferencesError::InvalidInput("missing pinned boolean".to_owned()))?;
    let item = items
        .iter_mut()
        .find(|entry| entry.id == id)
        .ok_or_else(|| ReferencesError::NotFound(id.to_owned()))?;
    item.pinned = pinned;
    Ok(json!({ "reference": item }))
}

/// List references filtered by tag, pinnedOnly, targetId, and limit (`toolList`).
pub fn tool_list(items: &[ReferenceItem], input: &Value) -> Result<Value, ReferencesError> {
    let tag_filter = input
        .get("tag")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    let pinned_only = input
        .get("pinnedOnly")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let target_filter = input
        .get("targetId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let limit = match input.get("limit").and_then(Value::as_u64) {
        Some(n) if (1..=MAX_LIST_LIMIT as u64).contains(&n) => n as usize,
        Some(_) => {
            return Err(ReferencesError::InvalidInput(
                "limit must be between 1 and 100".to_owned(),
            ));
        }
        None => 50,
    };

    let filtered: Vec<&ReferenceItem> = items
        .iter()
        .filter(|item| !pinned_only || item.pinned)
        .filter(|item| {
            tag_filter
                .as_deref()
                .is_none_or(|t| item.tags.iter().any(|x| x == t))
        })
        .filter(|item| target_filter.is_none_or(|t| item.target_id.as_deref() == Some(t)))
        .take(limit)
        .collect();

    Ok(json!({
        "items": filtered,
        "count": filtered.len()
    }))
}

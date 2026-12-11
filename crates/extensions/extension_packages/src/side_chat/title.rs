//! Numbered child title helper ported from DeepSeek Harness
//! `packages/experimental/client-ui-sidechat/src/client/control.ts:20-37` (MIT,
//! Copyright (c) 2026 DeepSeek, rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`).

use std::collections::BTreeSet;

/// Increments a trailing fork number while preserving ASCII `(N)` or full-width
/// `（N）` parentheses; an unnumbered title starts with ` (1)`.
pub fn incremented_title(title: &str) -> String {
    if let Some(stripped) = title.strip_suffix(')')
        && let Some(open_idx) = stripped.rfind('(')
    {
        let digits = &stripped[open_idx + 1..];
        if !digits.is_empty()
            && digits.bytes().all(|b| b.is_ascii_digit())
            && let Ok(n) = digits.parse::<u128>()
        {
            return format!("{}({})", &stripped[..open_idx], n + 1);
        }
    }
    if let Some(stripped) = title.strip_suffix('）')
        && let Some(open_idx) = stripped.rfind('（')
    {
        let digits = &stripped[open_idx + '（'.len_utf8()..];
        if !digits.is_empty()
            && digits.bytes().all(|b| b.is_ascii_digit())
            && let Ok(n) = digits.parse::<u128>()
        {
            return format!("{}（{}）", &stripped[..open_idx], n + 1);
        }
    }
    format!("{title} (1)")
}

/// Increments the fork number until the candidate title is not already taken.
pub fn increased_fork_title(title: &str, taken: &BTreeSet<String>) -> String {
    let mut next = incremented_title(title);
    while taken.contains(&next) {
        next = incremented_title(&next);
    }
    next
}

//! What Markdown a view of this package may hold. The web renders `md` with
//! the app's static Markdown renderer; this check keeps out what would run,
//! load or navigate: raw HTML, images (a remote fetch on render), and links
//! whose target is not an `https:` or `mailto:` address. A problem names the
//! place and never repeats the text.

use lazy_regex::{regex, regex_is_match};

/// Checks one `md` widget's Markdown. `place` is the widget's path, such as
/// `view.widgets[2]`.
pub fn check_markdown(markdown: &str, place: &str) -> Result<(), String> {
    if regex_is_match!(r"(?i)\b(?:javascript|vbscript):", markdown) {
        return Err(format!("{place}.markdown should not name a script address"));
    }
    if regex_is_match!(r"<[A-Za-z!/?]", markdown) {
        return Err(format!(
            "{place}.markdown should hold no HTML tags or autolinks"
        ));
    }
    if markdown.contains("![") {
        return Err(format!("{place}.markdown should hold no images"));
    }
    let inline = regex!(r"\]\(\s*<?([^)\s>]*)");
    let reference = regex!(r"(?m)^\s{0,3}\[[^\]]+\]:\s*<?(\S*)");
    for captures in inline
        .captures_iter(markdown)
        .chain(reference.captures_iter(markdown))
    {
        let target = captures.get(1).map_or("", |found| found.as_str());
        if !allowed_target(target) {
            return Err(format!(
                "{place}.markdown should link only to https or mailto addresses"
            ));
        }
    }
    Ok(())
}

fn allowed_target(target: &str) -> bool {
    let lower = target.to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("mailto:")
}

//! Sites where a bot acts only under its owner's eyes.

use super::models::{Site, is_under};
use std::sync::LazyLock;

/// The domain names in `protected_sites.txt`.
pub(super) static PROTECTED_SITES: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    include_str!("protected_sites.txt")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect()
});

/// Whether `site` belongs to a bank, a payment system or a government service
/// that Rox lists.
#[must_use]
pub fn is_protected(site: &Site) -> bool {
    PROTECTED_SITES
        .iter()
        .any(|listed| is_under(site.as_str(), listed))
}

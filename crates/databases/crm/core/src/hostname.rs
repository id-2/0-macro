//! Hostnames in the domains that people, agents and imported records write.

use url::Host;

/// The ASCII hostname `domain` stands for, international names included.
/// None for text a URL would read as anything besides one host, such as
/// `example.com\path`.
#[must_use]
pub fn ascii_hostname(domain: &str) -> Option<String> {
    // Parsing a host decodes `%5C` and the like into other characters.
    if domain.contains('%') {
        return None;
    }

    let Ok(Host::Domain(host)) = Host::parse(domain) else {
        return None;
    };
    host.split('.').all(is_label).then_some(host)
}

fn is_label(label: &str) -> bool {
    const LONGEST: usize = 63;

    (1..=LONGEST).contains(&label.len())
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

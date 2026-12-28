use std::collections::HashSet;

use super::*;

#[test]
fn accepts_canonical_handles() {
    for handle in ["ada", "ada.lovelace", "ada-01", "ada_01", "-ada", "_ada"] {
        assert_eq!(MailboxHandle::parse(handle).unwrap().as_str(), handle);
    }
}

#[test]
fn rejects_invalid_and_reserved_handles() {
    for handle in [
        "ab",
        "admin",
        "ada@example.com",
        "..ada",
        ".ada",
        "ada.",
        "ada..lovelace",
        "Ada",
        "ada lovelace",
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "postmaster",
    ] {
        assert!(MailboxHandle::parse(handle).is_err(), "accepted {handle}");
    }
}

#[test]
fn parse_normalized_lowercases_and_trims_valid_handles() {
    assert_eq!(
        MailboxHandle::parse_normalized("Alice").unwrap().as_str(),
        "alice"
    );
    assert_eq!(
        MailboxHandle::parse_normalized("  Ada.Lovelace_01  ")
            .unwrap()
            .as_str(),
        "ada.lovelace_01"
    );
    for invalid in [
        ".alice",
        "alice.",
        "..alice",
        "al..ice",
        "ab",
        "DOCS",
        "  Pricing  ",
        "Delete-Account",
    ] {
        assert!(
            MailboxHandle::parse_normalized(invalid).is_err(),
            "accepted {invalid}"
        );
    }
}

#[test]
fn rejects_rox_one_web_routes_and_service_paths() {
    let rox_one_routes = [
        "app",
        "login",
        "account",
        "docs",
        "api",
        "download",
        "privacy",
        "terms",
        "pricing",
        "support",
        "status",
        "posts",
        "calls",
        "tasks",
        "calendar",
        "forms",
        "crm",
        "spreadsheets",
        "agents",
        "canvas",
        "routines",
        "github",
        "partners",
        "skills",
        "documents",
        "jobs",
        "drive",
        "email",
        "channels",
        "snippets",
        "databases",
        "booking-links",
        "delete-account",
        "replace-apps",
    ];

    for route in rox_one_routes {
        assert!(
            MailboxHandle::parse(route).is_err(),
            "parse accepted reserved route {route}"
        );
        assert!(
            MailboxHandle::parse_normalized(&route.to_ascii_uppercase()).is_err(),
            "parse_normalized accepted reserved route {route}"
        );
    }
}

#[test]
fn reserved_handles_contains_no_duplicates_and_are_lowercase() {
    let mut seen = HashSet::new();
    for &entry in RESERVED_HANDLES {
        assert_eq!(
            entry,
            entry.to_ascii_lowercase(),
            "reserved handle {entry} must be lowercase"
        );
        assert!(seen.insert(entry), "duplicate reserved handle {entry}");
    }
}

#[test]
fn address_and_profile_url_use_the_first_party_domain() {
    assert_eq!(ROX_MAIL_DOMAIN, "rox.one");
    let handle = MailboxHandle::parse("ada").unwrap();
    assert_eq!(handle.email_address(), format!("ada@{ROX_MAIL_DOMAIN}"));
    assert_eq!(
        handle.profile_url(),
        format!("https://{ROX_MAIL_DOMAIN}/@ada")
    );
}

#[test]
fn protects_service_names_without_invalidating_existing_mailboxes() {
    for name in [" STATS ", "ChangeLog", "Rox.One", "catch-all", "worker"] {
        assert!(MailboxHandle::parse_claim(name).is_err());
        let issued = MailboxHandle::parse_normalized(name).expect("read existing");
        assert!(issued.reserved_for_claim());
    }
    let valid = MailboxHandle::parse_claim("  Ada.Lovelace  ").expect("valid");
    assert_eq!(valid.profile_url(), "https://rox.one/@ada.lovelace");
    assert!(MailboxHandle::parse_claim("аda").is_err());
    for name in HISTORICAL_EXCLUSIONS {
        if name.len() >= 3 {
            assert!(RESERVED_HANDLES.binary_search(name).is_ok());
        }
    }
}

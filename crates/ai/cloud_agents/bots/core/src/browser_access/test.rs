use super::{protected::PROTECTED_SITES, *};

fn site(host: &str) -> Site {
    Site::parse(host).unwrap()
}

#[test]
fn only_the_domain_name_of_a_website_is_a_site() {
    assert_eq!(site(" Shop.Example.COM. ").as_str(), "shop.example.com");
    assert_eq!(
        site("xn--e1afmkfd.xn--p1ai").as_str(),
        "xn--e1afmkfd.xn--p1ai"
    );

    for host in [
        "",
        ".",
        "com",
        "localhost",
        "app.localhost",
        "metadata.google.internal",
        "127.0.0.1",
        "0x7f.0.0.0x1",
        "example.com:8443",
        "https://example.com",
        "example.com/path",
        "example..com",
        "*.example.com",
        "user@example.com",
        "evil.com\\.example.com",
        "exa mple.com",
        "пример.рф",
        "-a.example.com",
    ] {
        assert_eq!(Site::parse(host), Err(InvalidSite), "{host}");
    }
}

#[test]
fn a_site_stands_for_what_is_under_it_and_nothing_beside_it() {
    let example = site("example.com");
    assert!(example.covers(&example));
    assert!(example.covers(&site("mail.example.com")));
    assert!(!example.covers(&site("badexample.com")));
    assert!(!example.covers(&site("example.com.evil.net")));
    assert!(!site("mail.example.com").covers(&example));
}

#[test]
fn banks_payments_and_government_are_protected_with_everything_under_them() {
    for host in [
        "sberbank.ru",
        "online.sberbank.ru",
        "checkout.stripe.com",
        "www.gosuslugi.ru",
        "lkfl2.nalog.ru",
        "service.gov.uk",
        "irs.gov",
        "pay.google.com",
    ] {
        assert!(is_protected(&site(host)), "{host}");
    }
    for host in [
        "example.com",
        "google.com",
        "notsberbank.ru",
        "sberbank.ru.evil.net",
        "gov.example.com",
    ] {
        assert!(!is_protected(&site(host)), "{host}");
    }
}

/// An entry in any other form would match nothing, and nobody would notice.
#[test]
fn every_protected_entry_can_match() {
    assert!(PROTECTED_SITES.len() > 100);
    for entry in PROTECTED_SITES.iter() {
        assert!(is_protected(&site(&format!("www.{entry}"))), "{entry}");
    }
}

#[test]
fn the_owner_watches_for_a_minute_after_the_last_sign() {
    let now = Utc::now();
    assert!(!is_watching(None, now));
    assert!(is_watching(Some(now - TimeDelta::seconds(60)), now));
    assert!(!is_watching(Some(now - TimeDelta::seconds(61)), now));
}

#[test]
fn a_login_prints_nothing_of_itself() {
    let login = LoginSecret::new(b"sid=top-secret".to_vec());
    assert_eq!(format!("{login:?}"), "LoginSecret(..)");
}

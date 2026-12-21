use super::*;
use crate::scheme::RoxScheme;

/// Mirrors the app's real config: the allowlist holds only the SPA's own
/// origins, and the macro hosts are app-link hosts.
fn test_plugin() -> RoxNavigationPlugin {
    RoxNavigationPlugin::new(&[
        "tauri://localhost",
        "http://tauri.localhost",
        "http://localhost:3000",
    ])
    .unwrap()
    .with_app_link_hosts(&["rox.one", "dev.rox.one", "staging.rox.one"])
}

#[test]
fn get_destination_app_link_for_macro_app_path() {
    let plugin = test_plugin();
    let url = Url::parse("https://rox.one/app/component/doc123").unwrap();
    match plugin.get_destination(&url) {
        NavigationOutput::AppLink(scheme) => {
            assert_eq!(scheme.path(), "/component/doc123");
            assert_eq!(scheme.query(), None);
        }
        other => panic!("expected AppLink, got {other:?}"),
    }
}

#[test]
fn get_destination_app_link_preserves_query() {
    let plugin = test_plugin();
    let url = Url::parse("https://dev.rox.one/app/component/doc123?foo=bar").unwrap();
    match plugin.get_destination(&url) {
        NavigationOutput::AppLink(scheme) => {
            assert_eq!(scheme.path(), "/component/doc123");
            assert_eq!(scheme.query(), Some("foo=bar"));
        }
        other => panic!("expected AppLink, got {other:?}"),
    }
}

#[test]
fn get_destination_app_link_strips_www() {
    let plugin = test_plugin();
    let url = Url::parse("https://www.rox.one/app/component/doc123").unwrap();
    assert!(matches!(
        plugin.get_destination(&url),
        NavigationOutput::AppLink(_)
    ));
}

#[test]
fn get_destination_external_for_non_app_path_on_macro_host() {
    let plugin = test_plugin();
    for url in ["https://rox.one/pricing", "https://dev.rox.one/pricing"] {
        assert!(
            matches!(
                plugin.get_destination(&Url::parse(url).unwrap()),
                NavigationOutput::External(_)
            ),
            "{url}"
        );
    }
}

#[test]
fn get_destination_external_for_app_path_on_foreign_host() {
    let plugin = test_plugin();
    let url = Url::parse("https://auth-service.rox.one/app/component/doc123").unwrap();
    assert!(matches!(
        plugin.get_destination(&url),
        NavigationOutput::External(_)
    ));
}

#[test]
fn get_destination_internal_for_spa_origins() {
    let plugin = test_plugin();
    for url in [
        "tauri://localhost/index.html",
        "http://tauri.localhost/index.html",
        "http://localhost:3000/component/abc",
    ] {
        assert!(
            matches!(
                plugin.get_destination(&Url::parse(url).unwrap()),
                NavigationOutput::Internal
            ),
            "{url}"
        );
    }
}

/// If an app-link host is ever (re-)added to the allowlist, `/app` paths must
/// still be routed as app links instead of full-page loading the remote site
/// in the webview — the app-link check runs before the allowlist.
#[test]
fn get_destination_app_link_wins_over_allowlist() {
    let plugin = RoxNavigationPlugin::new(&["https://rox.one"])
        .unwrap()
        .with_app_link_hosts(&["rox.one"]);
    let app_url = Url::parse("https://rox.one/app/component/doc123").unwrap();
    assert!(matches!(
        plugin.get_destination(&app_url),
        NavigationOutput::AppLink(_)
    ));
    let site_url = Url::parse("https://rox.one/pricing").unwrap();
    assert!(matches!(
        plugin.get_destination(&site_url),
        NavigationOutput::Internal
    ));
}

#[test]
fn get_destination_no_app_link_hosts_keeps_old_behavior() {
    let plugin = RoxNavigationPlugin::new(&["https://rox.one"]).unwrap();
    let url = Url::parse("https://rox.one/app/component/doc123").unwrap();
    assert!(matches!(
        plugin.get_destination(&url),
        NavigationOutput::Internal
    ));
}

#[test]
fn popup_and_main_frame_share_external_url_policy() {
    let plugin = test_plugin();
    for input in [
        "https://github.com/macro-inc/macro/pull/7858",
        "http://example.com/",
        "mailto:hello@example.com",
        "tel:+15551234567",
        "codex://new?prompt=hello",
        "cursor://anysphere.cursor-deeplink/prompt?text=hello",
        "zed://agent?prompt=hello",
    ] {
        let url = Url::parse(input).unwrap();
        for destination in [
            plugin.get_destination(&url),
            plugin.new_window_destination(&url),
        ] {
            match destination {
                NavigationOutput::External(external) => assert_eq!(external.0.as_ref(), &url),
                other => panic!("expected External for {url}, got {other:?}"),
            }
        }
    }
}

#[test]
fn popup_app_links_include_same_origin_and_macro_scheme() {
    let plugin = test_plugin();
    for input in [
        "https://rox.one/app/mail?view=all",
        "https://dev.rox.one/app/mail?view=all",
        "https://www.rox.one/app/mail?view=all",
        "rox://mail?view=all",
        "rox:///mail?view=all",
        "rox://app/mail?view=all",
        "macro:///mail?view=all",
        "macro://app/mail?view=all",
        "tauri://localhost/app/mail?view=all",
        "http://tauri.localhost/app/mail?view=all",
        "http://localhost:3000/app/mail?view=all",
        "tauri://localhost/mail?view=all",
        "http://localhost:3000/mail?view=all",
    ] {
        let url = Url::parse(input).unwrap();
        match plugin.new_window_destination(&url) {
            NavigationOutput::AppLink(scheme) => {
                assert_eq!(scheme.path(), "/mail", "{url}");
                assert_eq!(scheme.query(), Some("view=all"), "{url}");
            }
            other => panic!("expected AppLink for {url}, got {other:?}"),
        }
    }
}

#[test]
fn rox_scheme_routes_kb_and_app_deep_links_and_preserves_legacy_scheme() {
    let plugin = test_plugin();

    for input in [
        "rox://kb/doc_123",
        "rox:///kb/doc_123",
        "rox://app/kb/doc_123",
        "macro://kb/doc_123",
    ] {
        let url = Url::parse(input).unwrap();
        let scheme = RoxScheme::new(url.clone()).unwrap();
        assert_eq!(scheme.path(), "/kb", "{input}");
        assert_eq!(scheme.query(), Some("record=doc_123"), "{input}");

        match plugin.get_destination(&url) {
            NavigationOutput::AppLink(dest_scheme) => {
                assert_eq!(dest_scheme.path(), "/kb", "{input}");
                assert_eq!(dest_scheme.query(), Some("record=doc_123"), "{input}");
            }
            other => panic!("expected AppLink for {input}, got {other:?}"),
        }
    }

    let kb_with_extras = Url::parse("rox://kb/doc%20456?tab=links#backlinks").unwrap();
    let kb_scheme = RoxScheme::new(kb_with_extras).unwrap();
    assert_eq!(kb_scheme.path(), "/kb");
    assert_eq!(kb_scheme.query(), Some("record=doc+456&tab=links"));
    assert_eq!(kb_scheme.fragment(), Some("backlinks"));

    let kb_root = RoxScheme::new(Url::parse("rox://kb?smartGroup=sg_1").unwrap()).unwrap();
    assert_eq!(kb_root.path(), "/kb");
    assert_eq!(kb_root.query(), Some("smartGroup=sg_1"));

    let app_route =
        RoxScheme::new(Url::parse("rox://app/channel/ch_99?msg=1#top").unwrap()).unwrap();
    assert_eq!(app_route.path(), "/channel/ch_99");
    assert_eq!(app_route.query(), Some("msg=1"));
    assert_eq!(app_route.fragment(), Some("top"));

    let bare_app = RoxScheme::new(Url::parse("rox://app").unwrap()).unwrap();
    assert_eq!(bare_app.path(), "/");

    let legacy_callback =
        RoxScheme::new(Url::parse("macro://inbox-link-callback?link_id=abc").unwrap()).unwrap();
    assert_eq!(legacy_callback.path(), "/inbox-link-callback");
    assert_eq!(legacy_callback.query(), Some("link_id=abc"));
}

#[test]
fn rox_scheme_rejects_unsupported_schemes_and_invalid_kb_paths() {
    for invalid in [
        "x-devonthink-item://ABC-123",
        "x-rox://kb/doc_123",
        "https://rox.one/app/kb/doc_123",
        "rox://kb/doc_123/nested",
        "rox://kb/%20",
    ] {
        let url = Url::parse(invalid).unwrap();
        assert!(RoxScheme::new(url).is_err(), "{invalid} should be rejected");
    }
}

#[test]
fn standalone_html_popup_remains_internal_and_is_allowed() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tauri::Listener;

    let app = tauri::test::mock_builder()
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .unwrap();
    let received = Arc::new(AtomicUsize::new(0));
    let events = received.clone();
    app.listen("navigate", move |_| {
        events.fetch_add(1, Ordering::Relaxed);
    });

    let plugin = test_plugin();
    for input in [
        "http://localhost:3000/billing-lab.html",
        "http://localhost:3000/billing-lab.html?scenario=paid#details",
        "tauri://localhost/billing-lab.html",
        "http://tauri.localhost/another-document.html",
    ] {
        let url = Url::parse(input).unwrap();
        assert!(
            matches!(
                plugin.new_window_destination(&url),
                NavigationOutput::Internal
            ),
            "{url}"
        );
        assert!(
            matches!(
                plugin.on_new_window(app.handle(), &url),
                tauri::webview::NewWindowResponse::Allow
            ),
            "{url}"
        );
    }
    assert_eq!(received.load(Ordering::Relaxed), 0);
}

#[test]
fn standalone_html_does_not_bypass_origin_policy() {
    let plugin = test_plugin();
    for input in [
        "https://example.com/billing-lab.html",
        "http://localhost:9999/billing-lab.html",
    ] {
        assert!(
            matches!(
                plugin.new_window_destination(&Url::parse(input).unwrap()),
                NavigationOutput::External(_)
            ),
            "{input}"
        );
    }
    assert!(matches!(
        plugin.new_window_destination(&Url::parse("file:///etc/billing-lab.html").unwrap()),
        NavigationOutput::Blocked
    ));
}

#[test]
fn browser_only_urls_and_untrusted_local_files_are_blocked() {
    let plugin = test_plugin();
    for input in [
        "about:blank",
        "javascript:alert(1)",
        "data:text/html,test",
        "blob:tauri://localhost/123",
        "file:///etc/passwd",
    ] {
        let url = Url::parse(input).unwrap();
        assert!(
            matches!(plugin.get_destination(&url), NavigationOutput::Blocked),
            "{url}"
        );
        assert!(
            matches!(
                plugin.new_window_destination(&url),
                NavigationOutput::Blocked
            ),
            "{url}"
        );
    }
}

#[test]
fn popup_app_link_emits_once_and_never_creates_a_webview() {
    use std::sync::Mutex;
    use tauri::Listener;

    let app = tauri::test::mock_builder()
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .unwrap();
    let received = Arc::new(Mutex::new(Vec::new()));
    let events = received.clone();
    app.listen("navigate", move |event| {
        events
            .lock()
            .unwrap()
            .push(serde_json::from_str::<serde_json::Value>(event.payload()).unwrap());
    });

    let response = test_plugin().on_new_window(
        app.handle(),
        &Url::parse("https://rox.one/app/mail?view=all").unwrap(),
    );

    assert!(matches!(response, tauri::webview::NewWindowResponse::Deny));
    assert_eq!(
        *received.lock().unwrap(),
        vec![serde_json::json!({"path": "/mail", "query": "view=all"})],
    );
    assert!(app.webview_windows().is_empty());

    received.lock().unwrap().clear();
    test_plugin().on_new_window(
        app.handle(),
        &Url::parse("https://rox.one/app/booking/id#token").unwrap(),
    );
    assert_eq!(
        *received.lock().unwrap(),
        vec![serde_json::json!({"path": "/booking/id", "query": "", "fragment": "token"})],
    );
}

#[test]
fn open_external_routes_app_links_and_leaves_standalone_documents_to_the_page() {
    use std::sync::Mutex;
    use tauri::Listener;

    let app = tauri::test::mock_builder()
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .unwrap();
    let received = Arc::new(Mutex::new(Vec::new()));
    let events = received.clone();
    app.listen("navigate", move |event| {
        events
            .lock()
            .unwrap()
            .push(serde_json::from_str::<serde_json::Value>(event.payload()).unwrap());
    });
    let plugin = test_plugin();

    assert!(plugin.open_external(
        app.handle(),
        &Url::parse("https://rox.one/app/mail?view=all").unwrap(),
    ));
    assert_eq!(
        *received.lock().unwrap(),
        vec![serde_json::json!({"path": "/mail", "query": "view=all"})],
    );

    assert!(plugin.open_external(app.handle(), &Url::parse("javascript:alert(1)").unwrap()));
    assert!(!plugin.open_external(
        app.handle(),
        &Url::parse("http://tauri.localhost/presenter.html").unwrap(),
    ));
    assert_eq!(received.lock().unwrap().len(), 1);
    assert!(app.webview_windows().is_empty());
}

#[test]
fn blocked_popup_neither_opens_nor_emits_navigation() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tauri::Listener;

    let app = tauri::test::mock_builder()
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .unwrap();
    let received = Arc::new(AtomicUsize::new(0));
    let events = received.clone();
    app.listen("navigate", move |_| {
        events.fetch_add(1, Ordering::Relaxed);
    });
    // No opener plugin is installed: browser-only URLs must never reach it.
    let response = test_plugin().on_new_window(app.handle(), &Url::parse("about:blank").unwrap());
    assert!(matches!(response, tauri::webview::NewWindowResponse::Deny));
    assert_eq!(received.load(Ordering::Relaxed), 0);
}

/// Only the webview's own origins load in place. App links go to the SPA
/// router, other pages to the system, and browser-only URLs nowhere.
#[test]
fn only_the_webviews_own_origins_load_in_the_webview() {
    let plugin = test_plugin();
    for input in [
        "tauri://localhost/index.html",
        "http://tauri.localhost/index.html",
        "http://localhost:3000/component/abc",
    ] {
        assert!(
            plugin.loads_in_webview(&Url::parse(input).unwrap()),
            "{input}"
        );
    }
    for input in [
        "https://rox.one/app/component/doc123",
        "https://pipedream.com/_static/connect.html?token=ctok_1&app=github",
        "https://example.com/",
        "about:blank",
        "file:///etc/passwd",
    ] {
        assert!(
            !plugin.loads_in_webview(&Url::parse(input).unwrap()),
            "{input}"
        );
    }
}

#[test]
fn from_url_extracts_correct_path_from_universal_link() {
    let url = Url::parse("https://rox.one/app/component/doc123").unwrap();
    let result = RoxScheme::from_url(&url).unwrap();
    assert_eq!(result.path(), "/component/doc123");
    assert_eq!(result.query(), None);
}

#[test]
fn from_url_extracts_path_and_query_from_universal_link() {
    let url = Url::parse("https://rox.one/app/component/doc123?foo=bar").unwrap();
    let result = RoxScheme::from_url(&url).unwrap();
    assert_eq!(result.path(), "/component/doc123");
    assert_eq!(result.query(), Some("foo=bar"));
}

#[test]
fn from_url_keeps_the_fragment_of_a_universal_link() {
    let url = Url::parse("https://rox.one/app/booking/id?foo=bar#token").unwrap();
    let result = RoxScheme::from_url(&url).unwrap();
    assert_eq!(result.path(), "/booking/id");
    assert_eq!(result.query(), Some("foo=bar"));
    assert_eq!(result.fragment(), Some("token"));
}

#[test]
fn from_url_reads_the_route_from_a_webview_fragment() {
    let url = Url::parse("tauri://localhost/#/app/booking/id#token").unwrap();
    let result = RoxScheme::from_url(&url).unwrap();
    assert_eq!(result.path(), "/booking/id");
    assert_eq!(result.fragment(), Some("token"));

    let url = Url::parse("tauri://localhost/#/mail?view=all").unwrap();
    let result = RoxScheme::from_url(&url).unwrap();
    assert_eq!(result.path(), "/mail");
    assert_eq!(result.query(), Some("view=all"));
    assert_eq!(result.fragment(), None);
}

#[test]
fn from_url_strips_bare_app_path() {
    let url = Url::parse("https://rox.one/app").unwrap();
    let result = RoxScheme::from_url(&url).unwrap();
    assert_eq!(result.path(), "/");
}

#[test]
fn from_url_handles_nested_path() {
    let url = Url::parse("https://rox.one/app/component/nested/path/here").unwrap();
    let result = RoxScheme::from_url(&url).unwrap();
    assert_eq!(result.path(), "/component/nested/path/here");
}

#[test]
fn transform_external_url_adds_is_mobile_when_query_exists() {
    let url = Url::parse("https://example.com/path?foo=bar").unwrap();
    let result = transform_external_url(url);
    assert_eq!(
        result.query_pairs().find(|(k, _)| k == "is_mobile"),
        Some((Cow::Borrowed("is_mobile"), Cow::Borrowed("true")))
    );
}

#[test]
fn transform_external_url_no_query_does_not_add_is_mobile() {
    let url = Url::parse("https://example.com/path").unwrap();
    let result = transform_external_url(url);
    assert_eq!(result.query_pairs().find(|(k, _)| k == "is_mobile"), None);
}

#[test]
fn transform_external_url_preserves_existing_is_mobile_true() {
    let url = Url::parse("https://example.com/path?is_mobile=true").unwrap();
    let result = transform_external_url(url);
    let is_mobile_count = result
        .query_pairs()
        .filter(|(k, _)| k == "is_mobile")
        .count();
    assert_eq!(is_mobile_count, 1);
    assert_eq!(
        result.query_pairs().find(|(k, _)| k == "is_mobile"),
        Some((Cow::Borrowed("is_mobile"), Cow::Borrowed("true")))
    );
}

#[test]
fn transform_external_url_preserves_existing_is_mobile_false() {
    let url = Url::parse("https://example.com/path?is_mobile=false").unwrap();
    let result = transform_external_url(url);
    let is_mobile_count = result
        .query_pairs()
        .filter(|(k, _)| k == "is_mobile")
        .count();
    assert_eq!(is_mobile_count, 1);
    assert_eq!(
        result.query_pairs().find(|(k, _)| k == "is_mobile"),
        Some((Cow::Borrowed("is_mobile"), Cow::Borrowed("false")))
    );
}

#[test]
fn transform_external_url_preserves_other_query_params() {
    let url = Url::parse("https://example.com/path?foo=bar&baz=qux").unwrap();
    let result = transform_external_url(url);
    assert_eq!(
        result.query_pairs().find(|(k, _)| k == "foo"),
        Some((Cow::Borrowed("foo"), Cow::Borrowed("bar")))
    );
    assert_eq!(
        result.query_pairs().find(|(k, _)| k == "baz"),
        Some((Cow::Borrowed("baz"), Cow::Borrowed("qux")))
    );
    assert_eq!(
        result.query_pairs().find(|(k, _)| k == "is_mobile"),
        Some((Cow::Borrowed("is_mobile"), Cow::Borrowed("true")))
    );
}

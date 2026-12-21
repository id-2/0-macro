use super::*;

fn fetcher() -> HttpKbSourceFetcher {
    HttpKbSourceFetcher::new().expect("capture client builds")
}

#[tokio::test]
async fn telegram_exports_normalize_without_network() {
    let json = r#"{
      "name": "Digest",
      "type": "public_channel",
      "id": 42,
      "username": "digest",
      "messages": [
        { "id": 1, "type": "message", "date": "2026-04-12T10:00:00", "from": "Editor", "text": "Release notes" }
      ]
    }"#;

    let items = fetcher()
        .fetch(&KbSourceRequest::TelegramExport {
            json: json.to_string(),
        })
        .await
        .expect("export parses");

    assert_eq!(items.len(), 1);
    assert_eq!(items[0].canonical_url, "https://t.me/digest/1");
    assert!(items[0].markdown_body.contains("Release notes"));
    assert!(!items[0].content_sha256.is_empty());
}

#[tokio::test]
async fn malformed_telegram_export_is_a_bad_request() {
    let err = fetcher()
        .fetch(&KbSourceRequest::TelegramExport {
            json: "not json".to_string(),
        })
        .await
        .expect_err("malformed export fails");

    assert!(matches!(err, KbCaptureFailure::InvalidRequest(_)));
}

#[tokio::test]
async fn private_and_non_http_targets_are_refused_before_fetching() {
    let blocked = fetcher()
        .fetch(&KbSourceRequest::Url {
            kind: KbExternalSourceKind::WebPage,
            url: "http://169.254.169.254/latest/meta-data".to_string(),
        })
        .await
        .expect_err("metadata endpoint is blocked");
    assert!(matches!(blocked, KbCaptureFailure::BlockedTarget(_)));

    let scheme = fetcher()
        .fetch(&KbSourceRequest::Url {
            kind: KbExternalSourceKind::Feed,
            url: "file:///etc/passwd".to_string(),
        })
        .await
        .expect_err("file scheme is rejected");
    assert!(matches!(scheme, KbCaptureFailure::InvalidRequest(_)));
}

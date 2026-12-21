use chrono::NaiveDate;
use serde_json::{Value, json};
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::{ExaApiKey, ExaClient};
use web_search_core::models::{
    Billed, FetchedPage, PageRequest, ProviderError, SearchQuery, WebSearchResult, WebSearchTopic,
};
use web_search_core::ports::SearchProvider;

fn plain_query() -> SearchQuery {
    SearchQuery {
        query: "rox".into(),
        domains: vec![],
        exclude_domains: vec![],
        since: None,
        topic: WebSearchTopic::General,
        max_results: 5,
        include_content: false,
    }
}

fn page() -> PageRequest {
    PageRequest {
        url: "https://example.com/a".parse().unwrap(),
    }
}

/// A server that answers `route` once with `response` when the body is `body`.
async fn server(route: &str, body: Value, response: ResponseTemplate) -> (MockServer, ExaClient) {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(route))
        .and(header("x-api-key", "exa-test"))
        .and(body_json(body))
        .respond_with(response)
        .expect(1)
        .mount(&server)
        .await;
    let client = ExaClient::with_base_url(&ExaApiKey::new_testing("exa-test"), &server.uri());
    (server, client)
}

fn plain_search_body() -> Value {
    json!({
        "query": "rox",
        "type": "auto",
        "numResults": 5,
        "contents": {"highlights": {"maxCharacters": 1000}}
    })
}

fn fetch_body() -> Value {
    json!({"urls": ["https://example.com/a"], "text": {"maxCharacters": 100_001}})
}

#[tokio::test]
async fn search_sends_typed_filters_and_maps_results() {
    let (_server, client) = server(
        "/search",
        json!({
            "query": "rox",
            "type": "auto",
            "numResults": 2,
            "category": "news",
            "includeDomains": ["tokio.rs"],
            "excludeDomains": ["reddit.com"],
            "startPublishedDate": "2025-10-01T00:00:00.000Z",
            "contents": {"highlights": {"maxCharacters": 1000}, "text": {"maxCharacters": 8000}}
        }),
        ResponseTemplate::new(200).set_body_json(json!({
            "requestId": "r",
            "results": [
                {"id": "1", "url": "https://tokio.rs/a", "title": "Tokio", "publishedDate": "2025-10-14T09:00:00.000Z",
                 "highlights": ["first", "second"], "text": "# Tokio"},
                {"id": "2", "url": "https://tokio.rs/b", "title": null}
            ],
            "costDollars": {"total": 0.007}
        })),
    )
    .await;

    let billed = client
        .search(&SearchQuery {
            domains: vec!["tokio.rs".into()],
            exclude_domains: vec!["reddit.com".into()],
            since: NaiveDate::from_ymd_opt(2025, 10, 1),
            topic: WebSearchTopic::News,
            max_results: 2,
            include_content: true,
            ..plain_query()
        })
        .await
        .unwrap();

    assert_eq!(
        billed,
        Billed {
            credits: Some(7),
            value: vec![
                WebSearchResult {
                    title: "Tokio".into(),
                    url: "https://tokio.rs/a".into(),
                    snippet: "first\nsecond".into(),
                    published_at: Some("2025-10-14T09:00:00.000Z".into()),
                    content: Some("# Tokio".into()),
                },
                WebSearchResult {
                    title: "https://tokio.rs/b".into(),
                    url: "https://tokio.rs/b".into(),
                    snippet: String::new(),
                    published_at: None,
                    content: None,
                },
            ],
        }
    );
}

#[tokio::test]
async fn search_omits_unset_filters_and_never_records_a_free_call() {
    let (_server, client) = server(
        "/search",
        plain_search_body(),
        ResponseTemplate::new(200).set_body_json(json!({"results": []})),
    )
    .await;

    let billed = client.search(&plain_query()).await.unwrap();

    assert_eq!(billed.credits, Some(7));
    assert!(billed.value.is_empty());
}

#[tokio::test]
async fn a_part_of_a_credit_rounds_up() {
    let (_server, client) = server(
        "/search",
        plain_search_body(),
        ResponseTemplate::new(200)
            .set_body_json(json!({"results": [], "costDollars": {"total": 0.0052}})),
    )
    .await;

    assert_eq!(
        client.search(&plain_query()).await.unwrap().credits,
        Some(6)
    );
}

#[tokio::test]
async fn fetch_returns_the_page_text() {
    let (_server, client) = server(
        "/contents",
        fetch_body(),
        ResponseTemplate::new(200).set_body_json(json!({
            "results": [{"url": "https://example.com/a", "title": "Example", "text": "# Example"}],
            "statuses": [{"id": "https://example.com/a", "status": "success"}],
            "costDollars": {"total": 0.001}
        })),
    )
    .await;

    assert_eq!(
        client.fetch(&page()).await.unwrap(),
        Billed {
            credits: Some(1),
            value: FetchedPage {
                url: "https://example.com/a".into(),
                title: Some("Example".into()),
                content: "# Example".into(),
            },
        }
    );
}

#[tokio::test]
async fn fetch_says_why_a_page_could_not_be_read() {
    let (_server, client) = server(
        "/contents",
        fetch_body(),
        ResponseTemplate::new(200).set_body_json(json!({
            "results": [],
            "statuses": [{"id": "https://example.com/a", "status": "error",
                          "error": {"tag": "CRAWL_NOT_FOUND", "httpStatusCode": 404}}]
        })),
    )
    .await;

    let error = client.fetch(&page()).await.unwrap_err();

    assert!(
        matches!(&error, ProviderError::PageUnavailable(reason) if reason == "CRAWL_NOT_FOUND"),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_used_up_plan_and_a_rate_limit_are_throttling() {
    for status in [402, 429] {
        let (_server, client) = server(
            "/search",
            plain_search_body(),
            ResponseTemplate::new(status),
        )
        .await;

        let error = client.search(&plain_query()).await.unwrap_err();

        assert!(
            matches!(error, ProviderError::Throttled(code) if code == status),
            "{error:?}"
        );
    }
}

#[tokio::test]
async fn a_refused_key_fails_without_naming_it() {
    let (_server, client) =
        server("/search", plain_search_body(), ResponseTemplate::new(401)).await;

    let error = client.search(&plain_query()).await.unwrap_err();

    assert!(matches!(error, ProviderError::Failed(_)), "{error:?}");
    assert!(!format!("{error:?}").contains("exa-test"));
}

#[tokio::test]
async fn an_unset_key_is_not_configured() {
    let client = ExaClient::new(&ExaApiKey::new_unset());

    assert!(matches!(
        client.search(&plain_query()).await.unwrap_err(),
        ProviderError::NotConfigured("EXA_API_KEY")
    ));
}

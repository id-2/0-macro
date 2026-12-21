//! Exa (<https://exa.ai/docs>) search and page contents adapter.
//!
//! Exa reports what a call cost in dollars, so one credit here is a tenth of a
//! cent ([`CREDIT_DOLLARS`]), the rate of the `exa` row in `ai_pricing`.

use std::time::Duration;

use anyhow::Context;
use async_trait::async_trait;
use reqwest::StatusCode;
use rox_env_var::maybe_env_var;
use serde::{Deserialize, Serialize};

use web_search_core::models::{
    Billed, FetchedPage, MAX_FETCH_CHARS, PageRequest, ProviderError, SEARCH_CONTENT_CHARS,
    SearchQuery, WebSearchResult, WebSearchTopic,
};
use web_search_core::ports::SearchProvider;

#[cfg(test)]
mod test;

maybe_env_var! {
    /// Exa API key. When set, Exa answers every web search and fetch. Never
    /// logged or sent to clients.
    pub struct ExaApiKey;
}

const API_BASE: &str = "https://api.exa.ai";
const KEY_NAME: &str = "EXA_API_KEY";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// Longest snippet asked for per search result.
const SNIPPET_CHARS: usize = 1_000;

/// What one recorded credit is worth.
const CREDIT_DOLLARS: f64 = 0.001;
/// Credits recorded when Exa leaves the cost out of an answer, so a paid call
/// is never recorded as free (<https://exa.ai/pricing>).
const SEARCH_CREDITS: u64 = 7;
const CONTENTS_CREDITS: u64 = 1;

/// Exa search and contents over HTTPS.
#[derive(Clone)]
pub struct ExaClient {
    http: reqwest::Client,
    base_url: String,
    api_key: Option<String>,
}

impl ExaClient {
    /// Read `EXA_API_KEY`; `None` when it is unset or blank.
    pub fn from_env() -> Option<Self> {
        let client = Self::new(&ExaApiKey::new().unwrap_or(ExaApiKey::Unset));
        client.api_key.is_some().then_some(client)
    }

    /// A client for `api_key`, or one whose calls fail as not configured
    /// when the key is unset or blank.
    pub fn new(api_key: &ExaApiKey) -> Self {
        Self::with_base_url(api_key, API_BASE)
    }

    /// A client against another base URL, for tests.
    pub fn with_base_url(api_key: &ExaApiKey, base_url: &str) -> Self {
        Self {
            http: reqwest::Client::builder()
                .timeout(REQUEST_TIMEOUT)
                .build()
                .expect("static reqwest configuration is valid"),
            base_url: base_url.trim_end_matches('/').to_owned(),
            api_key: api_key
                .value()
                .map(str::trim)
                .filter(|key| !key.is_empty())
                .map(str::to_owned),
        }
    }

    async fn post<Request: Serialize, Response: for<'de> Deserialize<'de>>(
        &self,
        path: &str,
        body: &Request,
    ) -> Result<Response, ProviderError> {
        let api_key = self
            .api_key
            .as_deref()
            .ok_or(ProviderError::NotConfigured(KEY_NAME))?;
        let response = self
            .http
            .post(format!("{}{path}", self.base_url))
            .header("x-api-key", api_key)
            .json(body)
            .send()
            .await
            .context("exa request failed")?;
        let status = response.status();
        // 402 is Exa's answer when the plan's credits or budget ran out.
        if matches!(
            status,
            StatusCode::TOO_MANY_REQUESTS | StatusCode::PAYMENT_REQUIRED
        ) {
            return Err(ProviderError::Throttled(status.as_u16()));
        }
        if !status.is_success() {
            return Err(ProviderError::Failed(anyhow::anyhow!(
                "exa {path} returned HTTP {status}"
            )));
        }
        Ok(response
            .json()
            .await
            .with_context(|| format!("exa {path} returned an unexpected body"))?)
    }
}

/// The reported cost in credits, rounded up, or `floor` when Exa reported none.
fn credits_or_floor(path: &str, cost: Option<Cost>, floor: u64) -> u64 {
    match cost {
        // The tolerance keeps a float such as 0.007 / 0.001 from rounding to 8.
        Some(cost) => (cost.total / CREDIT_DOLLARS - 1e-6).ceil().max(0.0) as u64,
        None => {
            tracing::warn!(path, credits = floor, "exa reported no cost");
            floor
        }
    }
}

#[async_trait]
impl SearchProvider for ExaClient {
    fn pricing_model(&self) -> &'static str {
        "exa"
    }

    async fn search(
        &self,
        query: &SearchQuery,
    ) -> Result<Billed<Vec<WebSearchResult>>, ProviderError> {
        let response: SearchResponse = self.post("/search", &SearchRequest::from(query)).await?;
        Ok(Billed {
            credits: Some(credits_or_floor(
                "/search",
                response.cost_dollars,
                SEARCH_CREDITS,
            )),
            value: response
                .results
                .into_iter()
                .map(|page| WebSearchResult {
                    title: page.title.unwrap_or_else(|| page.url.clone()),
                    url: page.url,
                    snippet: page.highlights.unwrap_or_default().join("\n"),
                    published_at: page.published_date,
                    content: page.text,
                })
                .collect(),
        })
    }

    async fn fetch(&self, request: &PageRequest) -> Result<Billed<FetchedPage>, ProviderError> {
        let response: ContentsResponse = self
            .post(
                "/contents",
                &ContentsRequest {
                    urls: [request.url.as_str()],
                    // One more than a caller can get, so a cut page is reported as cut.
                    text: TextOptions {
                        max_characters: MAX_FETCH_CHARS as usize + 1,
                    },
                },
            )
            .await?;
        let credits = Some(credits_or_floor(
            "/contents",
            response.cost_dollars,
            CONTENTS_CREDITS,
        ));
        let page =
            response.results.into_iter().next().and_then(|page| {
                Some((page.url, page.title, page.text.filter(|t| !t.is_empty())?))
            });
        match page {
            Some((url, title, content)) => Ok(Billed {
                credits,
                value: FetchedPage {
                    url,
                    title,
                    content,
                },
            }),
            None => Err(ProviderError::PageUnavailable(
                response
                    .statuses
                    .into_iter()
                    .find_map(|status| status.error)
                    .and_then(|error| error.tag)
                    .unwrap_or_else(|| "no content was returned".to_owned()),
            )),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SearchRequest<'a> {
    query: &'a str,
    #[serde(rename = "type")]
    search_type: &'static str,
    num_results: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    category: Option<&'static str>,
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    include_domains: &'a [String],
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    exclude_domains: &'a [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    start_published_date: Option<String>,
    contents: SearchContents,
}

#[derive(Debug, Serialize)]
struct SearchContents {
    highlights: TextOptions,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<TextOptions>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct TextOptions {
    max_characters: usize,
}

impl<'a> From<&'a SearchQuery> for SearchRequest<'a> {
    fn from(query: &'a SearchQuery) -> Self {
        Self {
            query: &query.query,
            search_type: "auto",
            num_results: query.max_results,
            category: match query.topic {
                WebSearchTopic::General => None,
                WebSearchTopic::News => Some("news"),
            },
            include_domains: &query.domains,
            exclude_domains: &query.exclude_domains,
            start_published_date: query
                .since
                .map(|date| date.format("%Y-%m-%dT00:00:00.000Z").to_string()),
            contents: SearchContents {
                highlights: TextOptions {
                    max_characters: SNIPPET_CHARS,
                },
                text: query.include_content.then_some(TextOptions {
                    max_characters: SEARCH_CONTENT_CHARS,
                }),
            },
        }
    }
}

#[derive(Debug, Serialize)]
struct ContentsRequest<'a> {
    urls: [&'a str; 1],
    text: TextOptions,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SearchResponse {
    results: Vec<Page>,
    #[serde(default)]
    cost_dollars: Option<Cost>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ContentsResponse {
    #[serde(default)]
    results: Vec<Page>,
    #[serde(default)]
    statuses: Vec<PageStatus>,
    #[serde(default)]
    cost_dollars: Option<Cost>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    url: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    published_date: Option<String>,
    #[serde(default)]
    highlights: Option<Vec<String>>,
    #[serde(default)]
    text: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PageStatus {
    #[serde(default)]
    error: Option<PageError>,
}

#[derive(Debug, Deserialize)]
struct PageError {
    #[serde(default)]
    tag: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Cost {
    total: f64,
}

//! OpenAI-compatible `/v1/embeddings` HTTP adapter implementing [`KbEmbedder`].

use std::{borrow::Cow, time::Duration};

use serde::{Deserialize, Serialize};

use kb_core::{
    models::{KB_EMBEDDING_DIMS, KbError},
    ports::KbEmbedder,
};

const DEFAULT_KB_EMBEDDING_MODEL: &str = "text-embedding-3-small";
const DEFAULT_OPENAI_BASE_URL: &str = "https://api.openai.com/v1";
const MAX_EMBEDDING_INPUT_CHARS: usize = 8_000;
const EMBEDDING_HTTP_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone)]
struct HttpEmbedderConfig {
    endpoint_url: String,
    api_key: Option<String>,
    model: String,
}

/// Outbound HTTP [`KbEmbedder`] calling an OpenAI-compatible `/v1/embeddings` endpoint.
///
/// Reads `KB_EMBEDDING_API_BASE` (falling back to `ROX_AI_BASE_URL`) and
/// `KB_EMBEDDING_API_KEY` (falling back to `ROX_AI_API_KEY` / `OPENAI_API_KEY`).
/// When unconfigured or offline, returns `Ok(None)` gracefully so local development
/// and tests never fail.
#[derive(Debug, Clone)]
pub struct HttpKbEmbedder {
    client: reqwest::Client,
    config: Option<HttpEmbedderConfig>,
}

#[derive(Serialize)]
struct OpenAiEmbeddingRequest<'a> {
    model: &'a str,
    input: &'a str,
    dimensions: usize,
}

#[derive(Deserialize)]
struct OpenAiEmbeddingResponse {
    data: Vec<OpenAiEmbeddingDatum>,
}

#[derive(Deserialize)]
struct OpenAiEmbeddingDatum {
    embedding: Vec<f32>,
}

fn normalize_embeddings_endpoint(base_url: &str) -> String {
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.ends_with("/embeddings") {
        trimmed.to_string()
    } else if trimmed.ends_with("/v1") {
        format!("{trimmed}/embeddings")
    } else {
        format!("{trimmed}/v1/embeddings")
    }
}

fn truncate_input(input: &str) -> Cow<'_, str> {
    if input.chars().count() <= MAX_EMBEDDING_INPUT_CHARS {
        Cow::Borrowed(input)
    } else {
        Cow::Owned(input.chars().take(MAX_EMBEDDING_INPUT_CHARS).collect())
    }
}

fn non_empty_env(name: &'static str) -> Option<String> {
    rox_env_var::maybe_read_env(name)
        .map(|val| val.trim().to_string())
        .filter(|val| !val.is_empty())
}

impl Default for HttpKbEmbedder {
    fn default() -> Self {
        Self::unconfigured()
    }
}

impl HttpKbEmbedder {
    /// Construct an explicitly unconfigured embedder that always yields `Ok(None)`.
    pub fn unconfigured() -> Self {
        let client = reqwest::Client::builder()
            .timeout(EMBEDDING_HTTP_TIMEOUT)
            .build()
            .unwrap_or_default();
        Self {
            client,
            config: None,
        }
    }

    /// Construct an embedder from process/secret configuration (`KB_EMBEDDING_API_BASE` / `ROX_AI_BASE_URL`).
    pub fn from_env() -> Self {
        let base_url =
            non_empty_env("KB_EMBEDDING_API_BASE").or_else(|| non_empty_env("ROX_AI_BASE_URL"));
        let api_key = non_empty_env("KB_EMBEDDING_API_KEY")
            .or_else(|| non_empty_env("ROX_AI_API_KEY"))
            .or_else(|| non_empty_env("OPENAI_API_KEY"));
        let model = non_empty_env("KB_EMBEDDING_MODEL")
            .unwrap_or_else(|| DEFAULT_KB_EMBEDDING_MODEL.to_string());

        let resolved_base = match (&base_url, &api_key) {
            (Some(base), _) => Some(base.as_str()),
            (None, Some(_)) => Some(DEFAULT_OPENAI_BASE_URL),
            (None, None) => None,
        };

        let Some(base) = resolved_base else {
            return Self::unconfigured();
        };

        Self::with_config(base, api_key, model)
    }

    /// Construct an embedder pointing at an explicit `base_url`, optional `api_key`, and `model`.
    pub fn with_config(
        base_url: impl Into<String>,
        api_key: Option<String>,
        model: impl Into<String>,
    ) -> Self {
        let base = base_url.into();
        if base.trim().is_empty() {
            return Self::unconfigured();
        }
        let client = reqwest::Client::builder()
            .timeout(EMBEDDING_HTTP_TIMEOUT)
            .build()
            .unwrap_or_default();
        Self {
            client,
            config: Some(HttpEmbedderConfig {
                endpoint_url: normalize_embeddings_endpoint(&base),
                api_key: api_key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty()),
                model: model.into(),
            }),
        }
    }
}

impl KbEmbedder for HttpKbEmbedder {
    async fn embed(&self, input: &str) -> Result<Option<Vec<f32>>, KbError> {
        let Some(cfg) = &self.config else {
            return Ok(None);
        };
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }

        let truncated = truncate_input(trimmed);
        let payload = OpenAiEmbeddingRequest {
            model: &cfg.model,
            input: truncated.as_ref(),
            dimensions: KB_EMBEDDING_DIMS,
        };

        let mut req = self.client.post(&cfg.endpoint_url).json(&payload);
        if let Some(token) = &cfg.api_key {
            req = req.bearer_auth(token);
        }

        let resp = match req.send().await {
            Ok(resp) => resp,
            Err(err) => {
                tracing::debug!(
                    error = %err,
                    endpoint = %cfg.endpoint_url,
                    "kb embedding endpoint unreachable; degrading gracefully to lexical search"
                );
                return Ok(None);
            }
        };

        if !resp.status().is_success() {
            tracing::warn!(
                status = %resp.status(),
                endpoint = %cfg.endpoint_url,
                "kb embedding endpoint returned non-success status; degrading gracefully"
            );
            return Ok(None);
        }

        let parsed: OpenAiEmbeddingResponse = match resp.json().await {
            Ok(body) => body,
            Err(err) => {
                tracing::warn!(
                    error = %err,
                    "failed to decode kb embedding response; degrading gracefully"
                );
                return Ok(None);
            }
        };

        let Some(first) = parsed.data.into_iter().next() else {
            return Ok(None);
        };

        if first.embedding.len() != KB_EMBEDDING_DIMS
            || !first.embedding.iter().all(|v| v.is_finite())
        {
            tracing::warn!(
                dims = first.embedding.len(),
                "kb embedding endpoint returned unexpected vector dimensions; degrading gracefully"
            );
            return Ok(None);
        }

        Ok(Some(first.embedding))
    }
}

#[cfg(test)]
mod tests {
    use tokio::{
        io::{AsyncReadExt as _, AsyncWriteExt as _},
        net::TcpListener,
    };

    use super::*;

    #[tokio::test]
    async fn unconfigured_and_offline_embedder_return_ok_none_gracefully() {
        let unconf = HttpKbEmbedder::unconfigured();
        assert_eq!(unconf.embed("hello world").await.unwrap(), None);

        // Bind and immediately drop to guarantee an unused closed local port.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);

        let offline = HttpKbEmbedder::with_config(
            format!("http://{addr}"),
            Some("test-key".into()),
            "text-embedding-3-small",
        );
        assert_eq!(offline.embed("vector query").await.unwrap(), None);
    }

    #[tokio::test]
    async fn parses_1536_dim_openai_compatible_embeddings_response() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buf = vec![0_u8; 4096];
            let n = stream.read(&mut buf).await.unwrap();
            let req_text = String::from_utf8_lossy(&buf[..n]);
            assert!(req_text.starts_with("POST /v1/embeddings "));
            assert!(
                req_text
                    .to_ascii_lowercase()
                    .contains("authorization: bearer secret-token")
            );

            let mut vec = vec![0.0_f32; 1536];
            vec[0] = 0.75;
            vec[1535] = -0.25;
            let body = serde_json::json!({
                "object": "list",
                "data": [{
                    "object": "embedding",
                    "index": 0,
                    "embedding": vec,
                }]
            })
            .to_string();
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            stream.write_all(resp.as_bytes()).await.unwrap();
        });

        let embedder = HttpKbEmbedder::with_config(
            format!("http://{addr}"),
            Some("secret-token".into()),
            "text-embedding-3-small",
        );
        let vec = embedder
            .embed("hexagonal knowledge base")
            .await
            .unwrap()
            .expect("should return 1536-dim vector");
        assert_eq!(vec.len(), 1536);
        assert_eq!(vec[0], 0.75);
        assert_eq!(vec[1535], -0.25);
        server.await.unwrap();
    }
}

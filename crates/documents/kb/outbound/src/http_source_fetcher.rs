//! SSRF-guarded HTTP adapter for [`KbSourceFetcher`] backed by the `kb_capture` connectors.

#[cfg(test)]
mod test;

use kb_capture::{CapturedKnowledgeItem, KbCaptureError, connectors, ssrf::SafeCaptureHttpClient};
use kb_core::capture::{
    KbCaptureFailure, KbExternalItem, KbExternalSourceKind, KbSourceFetcher, KbSourceRequest,
};

/// Top comments kept when capturing a Reddit thread.
const REDDIT_MAX_COMMENTS: usize = 20;

/// Fetches web pages, feeds, social posts, videos, papers, and threads over public-only HTTP.
#[derive(Clone)]
pub struct HttpKbSourceFetcher {
    client: SafeCaptureHttpClient,
}

impl HttpKbSourceFetcher {
    /// Build the fetcher with an SSRF-guarded HTTP client (public DNS only, checked redirects).
    pub fn new() -> Result<Self, KbCaptureError> {
        Ok(Self {
            client: SafeCaptureHttpClient::new()?,
        })
    }
}

impl KbSourceFetcher for HttpKbSourceFetcher {
    #[tracing::instrument(name = "kb.capture.fetch", err, skip_all)]
    async fn fetch(
        &self,
        request: &KbSourceRequest,
    ) -> Result<Vec<KbExternalItem>, KbCaptureFailure> {
        let items = match request {
            KbSourceRequest::Url { kind, url } => match kind {
                KbExternalSourceKind::WebPage => vec![
                    self.client
                        .clip_url(url)
                        .await
                        .map_err(map_error)?
                        .into_captured_item(),
                ],
                KbExternalSourceKind::Feed => {
                    self.client.fetch_feed(url).await.map_err(map_error)?
                }
                KbExternalSourceKind::XPost => {
                    vec![self.client.fetch_x_post(url).await.map_err(map_error)?]
                }
                KbExternalSourceKind::Arxiv => self
                    .client
                    .fetch_arxiv_paper(url)
                    .await
                    .map_err(map_error)?,
                KbExternalSourceKind::Reddit => vec![
                    self.client
                        .fetch_reddit_thread(url, REDDIT_MAX_COMMENTS)
                        .await
                        .map_err(map_error)?,
                ],
                KbExternalSourceKind::YouTube | KbExternalSourceKind::TelegramExport => {
                    return Err(KbCaptureFailure::InvalidRequest(format!(
                        "{} capture is not URL-addressed",
                        kind.tag()
                    )));
                }
            },
            KbSourceRequest::YouTube {
                url,
                transcript_url,
            } => vec![
                self.client
                    .fetch_youtube_video(url, transcript_url.as_deref())
                    .await
                    .map_err(map_error)?,
            ],
            // The export is the caller's own payload, so a parse failure is a bad request.
            KbSourceRequest::TelegramExport { json } => {
                connectors::parse_telegram_export_json(json)
                    .map_err(|err| KbCaptureFailure::InvalidRequest(err.to_string()))?
            }
        };
        Ok(items.into_iter().map(to_external_item).collect())
    }
}

fn to_external_item(item: CapturedKnowledgeItem) -> KbExternalItem {
    KbExternalItem {
        canonical_url: item.canonical_url,
        title: item.title,
        author: item.author,
        published_at: item.published_at,
        tags: item.tags,
        markdown_body: item.markdown_body,
        content_sha256: item.content_sha256,
    }
}

fn map_error(err: KbCaptureError) -> KbCaptureFailure {
    match err {
        KbCaptureError::InvalidUrl(_) | KbCaptureError::InvalidScheme(_) => {
            KbCaptureFailure::InvalidRequest(err.to_string())
        }
        KbCaptureError::BlockedEndpoint(_) => KbCaptureFailure::BlockedTarget(err.to_string()),
        KbCaptureError::Parse(_)
        | KbCaptureError::PayloadTooLarge { .. }
        | KbCaptureError::Http(_)
        | KbCaptureError::Io(_) => KbCaptureFailure::Upstream(err.to_string()),
    }
}

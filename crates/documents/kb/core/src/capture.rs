//! External source capture: the fetch port and the orchestration that turns web pages,
//! RSS/Atom feeds, X posts, YouTube videos, arXiv papers, Reddit threads, and Telegram
//! exports into Knowledge Base records.

#[cfg(test)]
mod test;

use std::{collections::HashSet, future::Future, sync::Arc};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::{
    models::{
        CaptureSource, CreateKbRecordCommand, KbError, KbRecordSummary, MAX_KB_PAYLOAD_BYTES,
    },
    ports::KbService,
};

/// Maximum number of records a single capture request may create (feeds can carry hundreds).
pub const MAX_CAPTURE_ITEMS: usize = 50;

/// External knowledge source a capture request reads from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum KbExternalSourceKind {
    /// Readable article extracted from an arbitrary web page.
    WebPage,
    /// RSS 2.0 or Atom 1.0 feed.
    Feed,
    /// X / Twitter post.
    XPost,
    /// YouTube video metadata and optional timed-text transcript.
    #[serde(rename = "youtube")]
    YouTube,
    /// arXiv paper metadata and abstract.
    Arxiv,
    /// Reddit thread with its top comments.
    Reddit,
    /// Telegram channel/chat JSON export supplied inline.
    TelegramExport,
}

impl KbExternalSourceKind {
    /// Tag applied to every record captured from this source.
    pub const fn tag(self) -> &'static str {
        match self {
            Self::WebPage => "web-clip",
            Self::Feed => "feed",
            Self::XPost => "x",
            Self::YouTube => "youtube",
            Self::Arxiv => "arxiv",
            Self::Reddit => "reddit",
            Self::TelegramExport => "telegram",
        }
    }

    /// Stored capture channel: fetched web content is a clip, an inline export is an upload.
    pub const fn capture_source(self) -> CaptureSource {
        match self {
            Self::TelegramExport => CaptureSource::Upload,
            _ => CaptureSource::WebClipper,
        }
    }
}

/// Request body for `POST /kb/v1/capture`.
#[derive(Debug, Clone, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CaptureKbSourceCommand {
    /// Source to read from.
    pub kind: KbExternalSourceKind,
    /// Public `http(s)` URL of the page, feed, post, video, paper, or thread (all kinds except `telegram_export`).
    #[serde(default)]
    pub url: Option<String>,
    /// Inline Telegram export JSON (`telegram_export` only).
    #[serde(default)]
    pub payload: Option<String>,
    /// Optional timed-text transcript URL (`youtube` only).
    #[serde(default)]
    pub transcript_url: Option<String>,
    /// Target KB database ID (defaults to the caller's Universal Inbox database).
    #[serde(default)]
    pub database_id: Option<Uuid>,
    /// Target Group `"Project"."id"` (if omitted, records land in `inbox` state).
    #[serde(default)]
    pub group_id: Option<String>,
    /// Extra tag names applied to every captured record.
    #[serde(default)]
    pub tags: Vec<String>,
}

/// Validated fetch request handed to a [`KbSourceFetcher`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KbSourceRequest {
    /// Fetch a URL-addressed source.
    Url {
        /// Source kind (never `TelegramExport`).
        kind: KbExternalSourceKind,
        /// Trimmed source URL.
        url: String,
    },
    /// Fetch a YouTube video and, when given, its transcript.
    YouTube {
        /// Trimmed video URL or ID.
        url: String,
        /// Trimmed transcript URL.
        transcript_url: Option<String>,
    },
    /// Normalize an inline Telegram export.
    TelegramExport {
        /// Raw export JSON.
        json: String,
    },
}

impl KbSourceRequest {
    /// Validate a capture command into a fetch request.
    pub fn from_command(cmd: &CaptureKbSourceCommand) -> Result<Self, KbCaptureFailure> {
        let url = cmd
            .url
            .as_deref()
            .map(str::trim)
            .filter(|url| !url.is_empty());
        match cmd.kind {
            KbExternalSourceKind::TelegramExport => {
                let json = cmd
                    .payload
                    .as_deref()
                    .filter(|payload| !payload.trim().is_empty())
                    .ok_or_else(|| {
                        KbCaptureFailure::InvalidRequest(
                            "telegram_export capture requires a JSON payload".into(),
                        )
                    })?;
                if json.len() > MAX_KB_PAYLOAD_BYTES {
                    return Err(KbCaptureFailure::InvalidRequest(format!(
                        "telegram_export payload exceeds {MAX_KB_PAYLOAD_BYTES} bytes"
                    )));
                }
                Ok(Self::TelegramExport {
                    json: json.to_string(),
                })
            }
            KbExternalSourceKind::YouTube => Ok(Self::YouTube {
                url: require_url(url, cmd.kind)?,
                transcript_url: cmd
                    .transcript_url
                    .as_deref()
                    .map(str::trim)
                    .filter(|url| !url.is_empty())
                    .map(str::to_string),
            }),
            kind => Ok(Self::Url {
                kind,
                url: require_url(url, kind)?,
            }),
        }
    }
}

fn require_url(url: Option<&str>, kind: KbExternalSourceKind) -> Result<String, KbCaptureFailure> {
    url.map(str::to_string).ok_or_else(|| {
        KbCaptureFailure::InvalidRequest(format!("{} capture requires a url", kind.tag()))
    })
}

/// Normalized item produced by a [`KbSourceFetcher`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KbExternalItem {
    /// Canonical URL of the captured resource.
    pub canonical_url: String,
    /// Human-readable title.
    pub title: String,
    /// Author or channel name.
    pub author: Option<String>,
    /// Publication timestamp as given by the source.
    pub published_at: Option<String>,
    /// Source-provided tags (hashtags, categories).
    pub tags: Vec<String>,
    /// Clean Markdown body.
    pub markdown_body: String,
    /// Lowercase hex SHA-256 of the normalized body, used to drop duplicates.
    pub content_sha256: String,
}

/// Why a capture request could not produce records.
#[derive(Debug, Error)]
pub enum KbCaptureFailure {
    /// The request is malformed (missing URL or payload, unsupported URL shape).
    #[error("{0}")]
    InvalidRequest(String),
    /// The target resolves to a private, loopback, link-local, or metadata address.
    #[error("{0}")]
    BlockedTarget(String),
    /// The upstream source failed or returned something that could not be parsed.
    #[error("{0}")]
    Upstream(String),
    /// Storing a captured record failed.
    #[error(transparent)]
    Kb(#[from] KbError),
}

/// Outbound port fetching and normalizing an external knowledge source.
pub trait KbSourceFetcher: Send + Sync + 'static {
    /// Fetch `request` and return its normalized items.
    fn fetch(
        &self,
        request: &KbSourceRequest,
    ) -> impl Future<Output = Result<Vec<KbExternalItem>, KbCaptureFailure>> + Send;
}

/// Port the capture service stores records through; every [`KbService`] provides it.
pub trait KbRecordWriter: Send + Sync + 'static {
    /// Create one KB record for `user_id`.
    fn create_record(
        &self,
        user_id: &str,
        cmd: CreateKbRecordCommand,
    ) -> impl Future<Output = Result<KbRecordSummary, KbError>> + Send;
}

impl<S: KbService> KbRecordWriter for S {
    fn create_record(
        &self,
        user_id: &str,
        cmd: CreateKbRecordCommand,
    ) -> impl Future<Output = Result<KbRecordSummary, KbError>> + Send {
        KbService::create_record(self, user_id, cmd)
    }
}

/// Response body for `POST /kb/v1/capture`.
#[derive(Debug, Clone, PartialEq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CaptureKbSourceResult {
    /// Records created, in source order.
    pub records: Vec<KbRecordSummary>,
    /// Items the source returned before de-duplication and the item cap.
    pub fetched_count: u32,
    /// Items dropped because their body duplicated an earlier item.
    pub duplicate_count: u32,
    /// Items dropped because the source returned more than [`MAX_CAPTURE_ITEMS`].
    pub truncated_count: u32,
}

/// Captures external sources into the Knowledge Base through a [`KbRecordWriter`].
pub struct KbCaptureService<S, F> {
    kb: Arc<S>,
    fetcher: F,
}

impl<S, F> KbCaptureService<S, F>
where
    S: KbRecordWriter,
    F: KbSourceFetcher,
{
    /// Build a capture service writing through `kb` and reading through `fetcher`.
    pub fn new(kb: Arc<S>, fetcher: F) -> Self {
        Self { kb, fetcher }
    }

    /// Fetch the requested source and store each unique item as a Markdown KB record.
    #[tracing::instrument(
        name = "kb.capture_source",
        err,
        skip_all,
        fields(kind = ?cmd.kind, fetched = tracing::field::Empty, created = tracing::field::Empty)
    )]
    pub async fn capture(
        &self,
        user_id: &str,
        cmd: CaptureKbSourceCommand,
    ) -> Result<CaptureKbSourceResult, KbCaptureFailure> {
        let request = KbSourceRequest::from_command(&cmd)?;
        let items = self.fetcher.fetch(&request).await?;
        let fetched_count = items.len();
        tracing::Span::current().record("fetched", fetched_count);
        if items.is_empty() {
            return Err(KbCaptureFailure::Upstream(
                "the source returned no capturable items".into(),
            ));
        }

        let mut seen = HashSet::with_capacity(items.len());
        let mut duplicate_count = 0u32;
        let mut unique = Vec::with_capacity(items.len().min(MAX_CAPTURE_ITEMS));
        let mut truncated_count = 0u32;
        for item in items {
            if !seen.insert(item.content_sha256.clone()) {
                duplicate_count += 1;
            } else if unique.len() == MAX_CAPTURE_ITEMS {
                truncated_count += 1;
            } else {
                unique.push(item);
            }
        }

        let mut records = Vec::with_capacity(unique.len());
        for item in unique {
            let record = self
                .kb
                .create_record(user_id, record_command(cmd.kind, item, &cmd))
                .await?;
            records.push(record);
        }
        tracing::Span::current().record("created", records.len());

        Ok(CaptureKbSourceResult {
            records,
            fetched_count: u32::try_from(fetched_count).unwrap_or(u32::MAX),
            duplicate_count,
            truncated_count,
        })
    }
}

/// Build the Markdown record command for one captured item: a provenance header followed by
/// the body, tagged with the source kind, the caller's tags, and the source's own tags.
pub fn record_command(
    kind: KbExternalSourceKind,
    item: KbExternalItem,
    cmd: &CaptureKbSourceCommand,
) -> CreateKbRecordCommand {
    let mut content = format!("# {}\n\n", item.title);
    if !item.canonical_url.is_empty() {
        content.push_str(&format!("- Source: <{}>\n", item.canonical_url));
    }
    if let Some(author) = &item.author {
        content.push_str(&format!("- Author: {author}\n"));
    }
    if let Some(published_at) = &item.published_at {
        content.push_str(&format!("- Published: {published_at}\n"));
    }
    content.push('\n');
    content.push_str(&item.markdown_body);

    let mut tags = Vec::with_capacity(1 + cmd.tags.len() + item.tags.len());
    for tag in std::iter::once(kind.tag())
        .chain(cmd.tags.iter().map(String::as_str))
        .chain(item.tags.iter().map(String::as_str))
    {
        let tag = tag.trim();
        if !tag.is_empty() && !tags.iter().any(|existing: &String| existing == tag) {
            tags.push(tag.to_string());
        }
    }

    CreateKbRecordCommand {
        document_id: None,
        title: Some(item.title),
        file_name: None,
        file_type: Some("md".to_string()),
        content: Some(content),
        html: None,
        content_base64: None,
        raw_eml: None,
        subject: None,
        from: None,
        to: None,
        source_url: (!item.canonical_url.is_empty()).then_some(item.canonical_url),
        capture_source: Some(kind.capture_source()),
        database_id: cmd.database_id,
        group_id: cmd.group_id.clone(),
        tags,
        embedding: None,
        source_object_id: None,
    }
}

//! Decode standard ChatGPT and Claude exports without extracting any ZIP entries.

use agent_session_core::archive::{
    ArchiveMessageInput, ArchiveRole, ArchiveSessionInput, MAX_ARCHIVE_MESSAGES,
    MAX_ARCHIVE_TEXT_BYTES, validate_archive_batch,
};
use chrono::{DateTime, Utc};
use onboarding_core::chat_export::ChatExportError as ExportError;
use serde::{
    Deserialize, Deserializer,
    de::{DeserializeSeed, Error, SeqAccess, Visitor},
};
use serde_json::value::RawValue;
use std::{
    collections::{HashMap, HashSet},
    fmt,
    io::{Cursor, Read},
};
use zip_inflate::{CompressionMethod, ZipArchive};

#[cfg(test)]
mod test;

pub(crate) const MAX_RAW_BYTES: usize = 32 * 1024 * 1024;
const MAX_MEMBER_BYTES: usize = 64 * 1024 * 1024;
const MAX_ZIP_ENTRIES: usize = 4_096;
const MAX_GRAPH_NODES: usize = 8_192;
const MAX_CONVERSATION_JSON_BYTES: usize = 8 * 1024 * 1024;
const MAX_MESSAGE_JSON_BYTES: usize = 512 * 1024;
const MAX_MESSAGE_BYTES: usize = 64 * 1024;
const MAX_TITLE_BYTES: usize = 512;
const MAX_ID_BYTES: usize = 512;

#[derive(Clone, Copy)]
pub(crate) struct Limits {
    expanded_bytes: usize,
    sessions: usize,
    messages: usize,
    text_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            expanded_bytes: 128 * 1024 * 1024,
            sessions: 2_000,
            messages: 40_000,
            text_bytes: 24 * 1024 * 1024,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Format {
    Json,
    Zip,
}

pub(crate) fn check_format(bytes: &[u8]) -> Result<Format, ExportError> {
    if bytes.len() > MAX_RAW_BYTES {
        return Err(ExportError::TooLarge);
    }
    if bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06") {
        return Ok(Format::Zip);
    }
    if json_bytes(bytes)
        .iter()
        .find(|byte| !byte.is_ascii_whitespace())
        == Some(&b'[')
    {
        return Ok(Format::Json);
    }
    Err(ExportError::UnsupportedFormat)
}

fn json_bytes(bytes: &[u8]) -> &[u8] {
    bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes)
}

pub(crate) fn parse_export(
    bytes: &[u8],
    format: Format,
    limits: Limits,
) -> Result<Vec<ArchiveSessionInput>, ExportError> {
    let mut collector = Collector::new(limits);
    match format {
        Format::Json => collector.read_json(bytes)?,
        Format::Zip => read_zip(bytes, &mut collector)?,
    }
    Ok(collector.sessions)
}

fn read_zip(bytes: &[u8], collector: &mut Collector) -> Result<(), ExportError> {
    let mut archive =
        ZipArchive::new(Cursor::new(bytes)).map_err(|_| ExportError::InvalidArchive)?;
    if archive.len() > MAX_ZIP_ENTRIES {
        return Err(ExportError::TooLarge);
    }

    let mut members = Vec::new();
    let mut advertised = 0usize;
    for index in 0..archive.len() {
        let member = archive
            .by_index_raw(index)
            .map_err(|_| ExportError::InvalidArchive)?;
        let name = member.name().map_err(|_| ExportError::InvalidArchive)?;
        let safe_name = name.trim_end_matches('/');
        // We never extract anything, but even ignored entries must not encode path traversal
        // or special files. Recognize forward-slash ZIP paths independently of the host OS.
        if safe_name.contains(['\\', ':', '\0'])
            || safe_name
                .split('/')
                .any(|part| matches!(part, "" | "." | ".."))
            || member
                .unix_mode()
                .is_some_and(|mode| !matches!(mode & 0o170000, 0 | 0o100000 | 0o040000))
        {
            return Err(ExportError::InvalidArchive);
        }
        let size = usize::try_from(member.size()).map_err(|_| ExportError::TooLarge)?;
        advertised = advertised.checked_add(size).ok_or(ExportError::TooLarge)?;
        if advertised > collector.limits.expanded_bytes {
            return Err(ExportError::TooLarge);
        }
        let leaf = safe_name.rsplit('/').next().unwrap_or(safe_name);
        if !member.is_dir() && is_conversation_file(leaf) {
            if !matches!(
                member.compression(),
                CompressionMethod::Stored | CompressionMethod::Deflated
            ) {
                return Err(ExportError::InvalidArchive);
            }
            if size > MAX_MEMBER_BYTES {
                return Err(ExportError::TooLarge);
            }
            members.push((name.into_owned(), index, size));
        }
    }
    if members.is_empty() {
        return Err(ExportError::InvalidArchive);
    }
    members.sort_unstable_by(|left, right| left.0.cmp(&right.0));

    let mut remaining = collector.limits.expanded_bytes;
    let mut content = Vec::new();
    for (_, index, size) in members {
        let member = archive
            .by_index(index)
            .map_err(|_| ExportError::InvalidArchive)?;
        let limit = remaining.min(MAX_MEMBER_BYTES);
        content.clear();
        member
            .take((limit + 1) as u64)
            .read_to_end(&mut content)
            .map_err(|_| ExportError::InvalidArchive)?;
        if content.len() > limit {
            return Err(ExportError::TooLarge);
        }
        if content.len() != size {
            return Err(ExportError::InvalidArchive);
        }
        remaining -= content.len();
        collector.read_json(&content)?;
    }
    Ok(())
}

fn is_conversation_file(name: &str) -> bool {
    if name == "conversations.json" {
        return true;
    }
    name.strip_suffix(".json")
        .and_then(|stem| {
            stem.strip_prefix("conversations-")
                .or_else(|| stem.strip_prefix("conversations_"))
        })
        .is_some_and(|suffix| {
            !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
        })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Provider {
    ChatGpt,
    Claude,
}

struct Collector {
    limits: Limits,
    provider: Option<Provider>,
    rows: usize,
    messages: usize,
    text_bytes: usize,
    sessions: Vec<ArchiveSessionInput>,
    failure: Option<ExportError>,
}

impl Collector {
    fn new(limits: Limits) -> Self {
        Self {
            limits,
            provider: None,
            rows: 0,
            messages: 0,
            text_bytes: 0,
            sessions: Vec::new(),
            failure: None,
        }
    }

    fn read_json(&mut self, bytes: &[u8]) -> Result<(), ExportError> {
        let mut deserializer = serde_json::Deserializer::from_slice(json_bytes(bytes));
        // Visit a row at a time, rather than constructing an unbounded JSON tree or Vec.
        if Rows(self).deserialize(&mut deserializer).is_err() || deserializer.end().is_err() {
            return Err(self.failure.take().unwrap_or(ExportError::InvalidExport));
        }
        Ok(())
    }

    fn push(&mut self, row: &RawValue) -> Result<(), ExportError> {
        self.rows += 1;
        if self.rows > self.limits.sessions || row.get().len() > MAX_CONVERSATION_JSON_BYTES {
            return Err(ExportError::TooLarge);
        }
        let conversation: Conversation<'_> = from_raw(row)?;
        let (provider, session) = match (conversation.mapping, conversation.chat_messages) {
            (Some(mapping), None) => (Provider::ChatGpt, conversation.chatgpt(mapping)?),
            (None, Some(messages)) => (Provider::Claude, conversation.claude(messages)?),
            _ => return Err(ExportError::InvalidExport),
        };
        if self.provider.is_some_and(|prior| prior != provider) {
            return Err(ExportError::InvalidExport);
        }
        self.provider = Some(provider);
        if let Some(session) = session {
            self.messages += session.messages.len();
            self.text_bytes += session_text_bytes(&session);
            if self.messages > self.limits.messages || self.text_bytes > self.limits.text_bytes {
                return Err(ExportError::TooLarge);
            }
            self.sessions.push(session);
        }
        Ok(())
    }
}

struct Rows<'a>(&'a mut Collector);

impl<'de> DeserializeSeed<'de> for Rows<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_seq(self)
    }
}

impl<'de> Visitor<'de> for Rows<'_> {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an array of exported conversations")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut rows: A) -> Result<(), A::Error> {
        while let Some(row) = rows.next_element::<&'de RawValue>()? {
            if let Err(error) = self.0.push(row) {
                self.0.failure = Some(error);
                return Err(A::Error::custom("invalid chat export"));
            }
        }
        Ok(())
    }
}

#[derive(Deserialize)]
struct Conversation<'a> {
    id: Option<String>,
    conversation_id: Option<String>,
    title: Option<String>,
    create_time: Option<f64>,
    update_time: Option<f64>,
    #[serde(borrow)]
    current_node: Option<&'a str>,
    #[serde(borrow)]
    mapping: Option<&'a RawValue>,
    uuid: Option<String>,
    name: Option<String>,
    created_at: Option<DateTime<Utc>>,
    updated_at: Option<DateTime<Utc>>,
    #[serde(borrow)]
    chat_messages: Option<&'a RawValue>,
}

impl Conversation<'_> {
    fn chatgpt(self, mapping: &RawValue) -> Result<Option<ArchiveSessionInput>, ExportError> {
        let id = self
            .id
            .or(self.conversation_id)
            .ok_or(ExportError::InvalidExport)?;
        let mapping: HashMap<&str, &RawValue> = from_raw(mapping)?;
        if mapping.len() > MAX_GRAPH_NODES {
            return Err(ExportError::TooLarge);
        }
        let mut builder = Transcript::default();
        // The active node follows the branch shown in ChatGPT. Reading all mapping nodes
        // would interleave superseded edits and regenerated answers into one transcript.
        let mut node_id = self.current_node;
        let mut seen = HashSet::new();
        while let Some(id) = node_id {
            if !seen.insert(id) {
                return Err(ExportError::InvalidExport);
            }
            let node: ChatGptNode<'_> =
                from_raw(mapping.get(id).ok_or(ExportError::InvalidExport)?)?;
            node_id = node.parent;
            if let Some(message) = node.message {
                builder.add(chatgpt_message(message)?)?;
            }
        }
        builder.messages.reverse();
        builder.session(
            "chatgpt",
            id,
            self.title,
            unix_time(self.create_time)?,
            unix_time(self.update_time)?,
        )
    }

    fn claude(self, raw_messages: &RawValue) -> Result<Option<ArchiveSessionInput>, ExportError> {
        let id = self.uuid.ok_or(ExportError::InvalidExport)?;
        let messages: Vec<&RawValue> = from_raw(raw_messages)?;
        if messages.len() > MAX_GRAPH_NODES {
            return Err(ExportError::TooLarge);
        }
        let mut builder = Transcript::default();
        for message in messages {
            builder.add(claude_message(message)?)?;
        }
        builder.session("claude", id, self.name, self.created_at, self.updated_at)
    }
}

#[derive(Deserialize)]
struct ChatGptNode<'a> {
    #[serde(borrow)]
    parent: Option<&'a str>,
    #[serde(borrow)]
    message: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct ChatGptMessage<'a> {
    #[serde(borrow)]
    author: ChatGptAuthor<'a>,
    create_time: Option<f64>,
    content: Option<ChatGptContent>,
    metadata: Option<ChatGptMetadata>,
}

#[derive(Deserialize)]
struct ChatGptAuthor<'a> {
    role: &'a str,
}

#[derive(Deserialize)]
struct ChatGptContent {
    parts: Option<Vec<ChatGptPart>>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ChatGptPart {
    Text(String),
    Other(serde::de::IgnoredAny),
}

#[derive(Deserialize)]
struct ChatGptMetadata {
    #[serde(default)]
    is_visually_hidden_from_conversation: bool,
}

fn chatgpt_message(raw: &RawValue) -> Result<Option<ArchiveMessageInput>, ExportError> {
    if raw.get().len() > MAX_MESSAGE_JSON_BYTES {
        return Err(ExportError::TooLarge);
    }
    let message: ChatGptMessage<'_> = from_raw(raw)?;
    if message
        .metadata
        .is_some_and(|metadata| metadata.is_visually_hidden_from_conversation)
    {
        return Ok(None);
    }
    let role = match message.author.role {
        "user" => ArchiveRole::User,
        "assistant" => ArchiveRole::Assistant,
        "system" => ArchiveRole::System,
        "tool" => ArchiveRole::Tool,
        _ => return Ok(None),
    };
    let mut content = String::new();
    for part in message
        .content
        .and_then(|item| item.parts)
        .unwrap_or_default()
    {
        if let ChatGptPart::Text(text) = part {
            append_piece(&mut content, text)?;
        }
    }
    new_message(role, content, unix_time(message.create_time)?)
}

#[derive(Deserialize)]
struct ClaudeMessage<'a> {
    sender: &'a str,
    text: Option<String>,
    #[serde(borrow)]
    content: Option<Vec<ClaudeBlock<'a>>>,
    created_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
struct ClaudeBlock<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    text: Option<String>,
}

fn claude_message(raw: &RawValue) -> Result<Option<ArchiveMessageInput>, ExportError> {
    if raw.get().len() > MAX_MESSAGE_JSON_BYTES {
        return Err(ExportError::TooLarge);
    }
    let message: ClaudeMessage<'_> = from_raw(raw)?;
    let role = match message.sender {
        "human" => ArchiveRole::User,
        "assistant" => ArchiveRole::Assistant,
        _ => return Ok(None),
    };
    let mut content = String::new();
    for block in message.content.unwrap_or_default() {
        if block.kind == "text"
            && let Some(text) = block.text
        {
            append_piece(&mut content, text)?;
        }
    }
    if content.is_empty() {
        content = message.text.unwrap_or_default();
    }
    new_message(role, content, message.created_at)
}

fn append_piece(content: &mut String, piece: String) -> Result<(), ExportError> {
    if piece.trim().is_empty() {
        return Ok(());
    }
    let separator = usize::from(!content.is_empty());
    if content.len() + piece.len() + separator > MAX_MESSAGE_BYTES {
        return Err(ExportError::TooLarge);
    }
    if content.is_empty() {
        *content = piece;
    } else {
        content.push('\n');
        content.push_str(&piece);
    }
    Ok(())
}

fn new_message(
    role: ArchiveRole,
    content: String,
    created_at: Option<DateTime<Utc>>,
) -> Result<Option<ArchiveMessageInput>, ExportError> {
    if content.len() > MAX_MESSAGE_BYTES {
        return Err(ExportError::TooLarge);
    }
    Ok((!content.trim().is_empty()).then_some(ArchiveMessageInput {
        role,
        content,
        created_at,
    }))
}

#[derive(Default)]
struct Transcript {
    messages: Vec<ArchiveMessageInput>,
    text_bytes: usize,
}

impl Transcript {
    fn add(&mut self, message: Option<ArchiveMessageInput>) -> Result<(), ExportError> {
        if let Some(message) = message {
            self.text_bytes += message.content.len();
            if self.messages.len() == MAX_ARCHIVE_MESSAGES
                || self.text_bytes > MAX_ARCHIVE_TEXT_BYTES
            {
                return Err(ExportError::TooLarge);
            }
            self.messages.push(message);
        }
        Ok(())
    }

    fn session(
        self,
        source: &str,
        external_id: String,
        title: Option<String>,
        created_at: Option<DateTime<Utc>>,
        updated_at: Option<DateTime<Utc>>,
    ) -> Result<Option<ArchiveSessionInput>, ExportError> {
        if external_id.trim().is_empty() {
            return Err(ExportError::InvalidExport);
        }
        if self.messages.is_empty() {
            return Ok(None);
        }
        let title = title
            .filter(|text| !text.trim().is_empty())
            .unwrap_or_else(|| "Untitled chat".to_owned());
        let title = if title.trim().len() == title.len() {
            title
        } else {
            title.trim().to_owned()
        };
        if external_id.len() > MAX_ID_BYTES
            || title.len() > MAX_TITLE_BYTES
            || self.text_bytes + source.len() + external_id.len() + title.len()
                > MAX_ARCHIVE_TEXT_BYTES
        {
            return Err(ExportError::TooLarge);
        }
        let created_at = created_at
            .or_else(|| {
                self.messages
                    .iter()
                    .filter_map(|message| message.created_at)
                    .min()
            })
            .or(updated_at)
            .ok_or(ExportError::InvalidExport)?;
        let updated_at = updated_at
            .or_else(|| {
                self.messages
                    .iter()
                    .filter_map(|message| message.created_at)
                    .max()
            })
            .unwrap_or(created_at);
        if created_at > updated_at {
            return Err(ExportError::InvalidExport);
        }
        let session = ArchiveSessionInput {
            source: source.to_owned(),
            external_id,
            title,
            created_at,
            updated_at,
            messages: self.messages,
        };
        validate_archive_batch(std::slice::from_ref(&session))
            .map_err(|_| ExportError::InvalidExport)?;
        Ok(Some(session))
    }
}

pub(crate) fn session_text_bytes(session: &ArchiveSessionInput) -> usize {
    session.source.len()
        + session.external_id.len()
        + session.title.len()
        + session
            .messages
            .iter()
            .map(|message| message.content.len())
            .sum::<usize>()
}

fn from_raw<'a, T: Deserialize<'a>>(raw: &'a RawValue) -> Result<T, ExportError> {
    serde_json::from_str(raw.get()).map_err(|_| ExportError::InvalidExport)
}

fn unix_time(seconds: Option<f64>) -> Result<Option<DateTime<Utc>>, ExportError> {
    seconds
        .map(|seconds| {
            let whole = seconds.floor();
            let nanos = ((seconds - whole) * 1_000_000_000.0) as u32;
            DateTime::from_timestamp(whole as i64, nanos).ok_or(ExportError::InvalidExport)
        })
        .transpose()
}

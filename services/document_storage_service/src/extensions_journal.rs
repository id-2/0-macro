//! A session's log as extensions read it: the allowlisted, secret-scrubbed
//! journal, one page at a time, and the latest plan.

use std::collections::BTreeMap;

use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use extension_packages::agent_traces::{JournalEntry as TracesJournalEntry, scrub_text};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::{PgPool, Postgres, QueryBuilder, Row};
use uuid::Uuid;

use crate::extensions_runtime::RuntimeError;

#[cfg(test)]
pub(crate) mod test;

/// The most entries one page holds.
const MAX_PAGE_ENTRIES: usize = 500;

/// The most log rows one query for a page looks through. The bound also makes
/// Postgres walk the session index: it can't estimate the filter on `content`
/// and would otherwise sort the whole session.
const MAX_SCANNED_ROWS: i64 = 5_000;

/// The most log rows of one session a search looks through.
const MAX_SEARCHED_ROWS: i64 = 1_000;

/// The log rows that become journal entries. The page limit counts only these,
/// so progress updates don't push messages out of a page.
const PROJECTED_ROWS: &str = "(
    (direction = 'to_runtime' AND content->>'method' = 'session/prompt')
    OR (direction = 'to_server' AND content->>'method' = 'session/update' AND (
        content #>> '{params,update,sessionUpdate}'
            IN ('agent_message_chunk', 'agent_thought_chunk', 'tool_call')
        OR (content #>> '{params,update,sessionUpdate}' = 'tool_call_update'
            AND lower(content #>> '{params,update,status}') IN ('completed', 'failed', 'error'))
    ))
    OR (direction = 'to_server' AND NOT content ? 'method'
        AND (content ? 'error' OR content #> '{result,stopReason}' IS NOT NULL))
)";

/// Which entries of a journal to read.
#[derive(Debug, Clone, Copy)]
pub(crate) struct JournalPage {
    /// Entries after this one, oldest first; without it, the newest entries.
    after: Option<Uuid>,
    limit: usize,
}

impl Default for JournalPage {
    fn default() -> Self {
        Self::newest(MAX_PAGE_ENTRIES)
    }
}

impl JournalPage {
    /// The newest `limit` entries.
    pub(crate) fn newest(limit: usize) -> Self {
        Self {
            after: None,
            limit: limit.clamp(1, MAX_PAGE_ENTRIES),
        }
    }

    /// The `{ afterEntryId, limit }` options of `sessions.journal`.
    pub(crate) fn from_options(options: Option<&Value>) -> Result<Self, RuntimeError> {
        let invalid = || RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input");
        let field = |name| {
            options
                .and_then(|options| options.get(name))
                .filter(|value| !value.is_null())
        };
        let mut page = match field("limit") {
            Some(limit) => {
                let limit = limit.as_u64().ok_or_else(invalid)?;
                Self::newest(usize::try_from(limit).unwrap_or(MAX_PAGE_ENTRIES))
            }
            None => Self::default(),
        };
        if let Some(after) = field("afterEntryId") {
            let after = after.as_str().ok_or_else(invalid)?;
            page.after = Some(Uuid::parse_str(after).map_err(|_| invalid())?);
        }
        Ok(page)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ApiProjectedJournalEntry {
    pub(crate) entry_id: String,
    pub(crate) at: String,
    pub(crate) turn: u64,
    pub(crate) kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) tool_call_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) parent_tool_call_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) tool_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) text: Option<String>,
}

impl ApiProjectedJournalEntry {
    fn into_trace(self, at_ms: i64) -> TracesJournalEntry {
        TracesJournalEntry {
            entry_id: self.entry_id,
            at_ms,
            turn: self.turn,
            kind: self.kind.to_owned(),
            tool_call_id: self.tool_call_id,
            parent_tool_call_id: self.parent_tool_call_id,
            tool_name: self.tool_name,
            status: self.status,
            text: self.text,
            error: None,
            exit_code: None,
            background: false,
        }
    }
}

/// The turns seen so far. A turn is a prompt, counted from the session's start.
#[derive(Default)]
struct Turns {
    current: u64,
    by_request: BTreeMap<String, u64>,
}

impl Turns {
    fn begin(&mut self, request: Option<String>) -> u64 {
        self.current += 1;
        if let Some(request) = request {
            self.by_request.insert(request, self.current);
        }
        self.current
    }
}

/// A JSON-RPC id: a string or a number.
fn request_id(content: &Value) -> Option<String> {
    match content.get("id")? {
        Value::String(id) => Some(id.clone()),
        Value::Number(id) => Some(id.to_string()),
        _ => None,
    }
}

fn strip_context_blocks(raw: &str) -> String {
    let mut s = raw.to_owned();
    for (open, close) in [
        ("<macrod-runtime>", "</macrod-runtime>"),
        ("<m-agent-context>", "</m-agent-context>"),
    ] {
        while let (Some(start), Some(end)) = (s.find(open), s.find(close)) {
            if end + close.len() <= start {
                break;
            }
            s.replace_range(start..end + close.len(), "");
        }
    }
    s.trim().to_owned()
}

struct Projection {
    turn: u64,
    kind: &'static str,
    tool_call_id: Option<String>,
    tool_name: Option<String>,
    status: Option<String>,
    text: Option<String>,
}

impl Projection {
    fn new(turn: u64, kind: &'static str) -> Self {
        Self {
            turn,
            kind,
            tool_call_id: None,
            tool_name: None,
            status: None,
            text: None,
        }
    }
}

fn project(direction: &str, content: &Value, turns: &mut Turns) -> Option<Projection> {
    let method = content.get("method").and_then(Value::as_str);
    match (direction, method) {
        ("to_runtime", Some("session/prompt")) => {
            let turn = turns.begin(request_id(content));
            let text = content
                .pointer("/params/prompt")
                .and_then(Value::as_array)
                .map(|parts| {
                    parts
                        .iter()
                        .filter_map(|part| part.get("text").and_then(Value::as_str))
                        .map(strip_context_blocks)
                        .filter(|text| !text.is_empty())
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .filter(|text| !text.is_empty())
                .map(|text| scrub_text(&text));
            Some(Projection {
                text,
                ..Projection::new(turn, "user_prompt")
            })
        }
        ("to_server", Some("session/update")) => {
            project_update(content.pointer("/params/update")?, turns.current.max(1))
        }
        ("to_server", None) => {
            let turn = *turns.by_request.get(&request_id(content)?)?;
            let failed = content.get("error").is_some();
            if !failed && content.pointer("/result/stopReason").is_none() {
                return None;
            }
            let text = failed
                .then(|| {
                    content
                        .pointer("/error/data")
                        .and_then(Value::as_str)
                        .or_else(|| content.pointer("/error/message").and_then(Value::as_str))
                })
                .flatten()
                .map(scrub_text);
            Some(Projection {
                status: Some(if failed { "failed" } else { "completed" }.to_owned()),
                text,
                ..Projection::new(turn, "lifecycle")
            })
        }
        _ => None,
    }
}

fn project_update(update: &Value, turn: u64) -> Option<Projection> {
    let string = |pointer: &str| update.pointer(pointer).and_then(Value::as_str);
    let tool_call_id = || string("/toolCallId").map(str::to_owned);
    match string("/sessionUpdate")? {
        "agent_message_chunk" => Some(Projection {
            text: string("/content/text").map(scrub_text),
            ..Projection::new(turn, "agent_message")
        }),
        "agent_thought_chunk" => Some(Projection {
            text: string("/content/text").map(scrub_text),
            ..Projection::new(turn, "agent_thought")
        }),
        "tool_call" => Some(Projection {
            tool_call_id: tool_call_id(),
            tool_name: Some(scrub_text(
                string("/_meta/macro/toolName")
                    .or_else(|| string("/title"))
                    .unwrap_or("tool"),
            )),
            status: Some(string("/status").unwrap_or("running").to_owned()),
            ..Projection::new(turn, "tool_call")
        }),
        "tool_call_update" => {
            // An update without a status leaves the call as it was.
            let status = match string("/status")?.to_ascii_lowercase().as_str() {
                "failed" | "error" => "failed",
                "completed" => "completed",
                _ => return None,
            };
            Some(Projection {
                tool_call_id: tool_call_id(),
                status: Some(status.to_owned()),
                ..Projection::new(turn, "tool_result")
            })
        }
        _ => None,
    }
}

struct LogRow {
    id: Uuid,
    direction: String,
    content: Value,
    created_at: DateTime<Utc>,
}

impl LogRow {
    fn position(&self) -> Position {
        (self.created_at, self.id)
    }
}

/// Where a row stands in the log.
type Position = (DateTime<Utc>, Uuid);

/// The part of the log one step reads.
#[derive(Debug, Clone, Copy)]
enum Scan {
    /// The rows after a position, oldest first.
    After(Position),
    /// The rows before a position, or the last ones, newest first.
    Before(Option<Position>),
}

impl Scan {
    async fn start(
        pool: &PgPool,
        session_id: Uuid,
        after: Option<Uuid>,
    ) -> Result<Self, RuntimeError> {
        let Some(after) = after else {
            return Ok(Self::Before(None));
        };
        let after_at = sqlx::query_scalar::<_, DateTime<Utc>>(
            "SELECT created_at FROM agent_session_log WHERE id = $1 AND agent_session_id = $2",
        )
        .bind(after)
        .bind(session_id)
        .fetch_optional(pool)
        .await
        .map_err(RuntimeError::db)?
        .ok_or_else(|| RuntimeError::new(StatusCode::NOT_FOUND, "not_found"))?;
        Ok(Self::After((after_at, after)))
    }

    /// The scan that goes on from `position`.
    fn from_position(self, position: Position) -> Self {
        match self {
            Self::After(_) => Self::After(position),
            Self::Before(_) => Self::Before(Some(position)),
        }
    }

    fn push_order(self, query: &mut QueryBuilder<'_, Postgres>) {
        query.push(match self {
            Self::After(_) => " ORDER BY created_at ASC, id ASC",
            Self::Before(_) => " ORDER BY created_at DESC, id DESC",
        });
    }

    /// The session's rows in this part of the log, in reading order.
    fn push_rows(self, query: &mut QueryBuilder<'_, Postgres>, session_id: Uuid) {
        query
            .push(" FROM agent_session_log WHERE agent_session_id = ")
            .push_bind(session_id);
        let (comparison, position) = match self {
            Self::After(position) => (" AND (created_at, id) > (", Some(position)),
            Self::Before(position) => (" AND (created_at, id) < (", position),
        };
        if let Some((at, id)) = position {
            query
                .push(comparison)
                .push_bind(at)
                .push(", ")
                .push_bind(id)
                .push(")");
        }
        self.push_order(query);
    }

    /// Up to `limit` journal rows among the next `scanned` log rows, oldest
    /// first.
    async fn rows(
        self,
        pool: &PgPool,
        session_id: Uuid,
        limit: usize,
        scanned: i64,
    ) -> Result<Vec<LogRow>, RuntimeError> {
        let mut query = QueryBuilder::<Postgres>::new(
            "SELECT id, direction, content, created_at FROM (
                 SELECT id, direction, content, created_at",
        );
        self.push_rows(&mut query, session_id);
        query
            .push(" LIMIT ")
            .push_bind(scanned)
            .push(") AS scanned WHERE ")
            .push(PROJECTED_ROWS);
        self.push_order(&mut query);
        query
            .push(" LIMIT ")
            .push_bind(i64::try_from(limit).unwrap_or(scanned));
        let mut rows = query
            .build()
            .fetch_all(pool)
            .await
            .and_then(|rows| {
                rows.into_iter()
                    .map(|row| {
                        Ok(LogRow {
                            id: row.try_get("id")?,
                            direction: row.try_get("direction")?,
                            content: row.try_get("content")?,
                            created_at: row.try_get("created_at")?,
                        })
                    })
                    .collect::<Result<Vec<_>, sqlx::Error>>()
            })
            .map_err(RuntimeError::db)?;
        if matches!(self, Self::Before(_)) {
            rows.reverse();
        }
        Ok(rows)
    }

    /// The scan after the next `scanned` log rows, or `None` when the log ends
    /// before that.
    async fn skip(
        self,
        pool: &PgPool,
        session_id: Uuid,
        scanned: i64,
    ) -> Result<Option<Self>, RuntimeError> {
        let mut query = QueryBuilder::<Postgres>::new("SELECT created_at, id");
        self.push_rows(&mut query, session_id);
        query.push(" LIMIT 1 OFFSET ").push_bind(scanned - 1);
        let last = query
            .build_query_as::<Position>()
            .fetch_optional(pool)
            .await
            .map_err(RuntimeError::db)?;
        Ok(last.map(|position| self.from_position(position)))
    }
}

/// The turns before `first`, with the latest prompt's id: its answer may be on
/// the page although the prompt is not. Unlike a page, this reads all of the
/// session's log up to `first`.
async fn turns_before(
    pool: &PgPool,
    session_id: Uuid,
    first: &LogRow,
) -> Result<Turns, RuntimeError> {
    let row = sqlx::query(
        "SELECT COUNT(*) AS turns,
                (array_agg(content->'id' ORDER BY created_at DESC, id DESC))[1] AS request
         FROM agent_session_log
         WHERE agent_session_id = $1
           AND (created_at, id) < ($2, $3)
           AND direction = 'to_runtime'
           AND content->>'method' = 'session/prompt'",
    )
    .bind(session_id)
    .bind(first.created_at)
    .bind(first.id)
    .fetch_one(pool)
    .await
    .map_err(RuntimeError::db)?;
    let turns: i64 = row.try_get("turns").map_err(RuntimeError::db)?;
    let request: Option<Value> = row.try_get("request").map_err(RuntimeError::db)?;
    let current = u64::try_from(turns).unwrap_or_default();
    Ok(Turns {
        current,
        by_request: request
            .and_then(|id| request_id(&json!({ "id": id })))
            .map(|id| (id, current))
            .into_iter()
            .collect(),
    })
}

fn project_rows(rows: &[LogRow], mut turns: Turns) -> Vec<(ApiProjectedJournalEntry, i64)> {
    rows.iter()
        .filter_map(|row| {
            let entry = project(&row.direction, &row.content, &mut turns)?;
            Some((
                ApiProjectedJournalEntry {
                    entry_id: row.id.to_string(),
                    at: row.created_at.to_rfc3339(),
                    turn: entry.turn,
                    kind: entry.kind,
                    tool_call_id: entry.tool_call_id,
                    parent_tool_call_id: None,
                    tool_name: entry.tool_name,
                    status: entry.status,
                    text: entry.text,
                },
                row.created_at.timestamp_millis(),
            ))
        })
        .collect()
}

/// The page's entries, oldest first. Empty only when the log holds no more: a
/// reader that follows the journal would otherwise stop at a long stretch of
/// progress updates.
async fn load_entries(
    pool: &PgPool,
    session_id: Uuid,
    page: JournalPage,
) -> Result<Vec<(ApiProjectedJournalEntry, i64)>, RuntimeError> {
    let mut scan = Scan::start(pool, session_id, page.after).await?;
    loop {
        let rows = scan
            .rows(pool, session_id, page.limit, MAX_SCANNED_ROWS)
            .await?;
        let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
            match scan.skip(pool, session_id, MAX_SCANNED_ROWS).await? {
                Some(next) => scan = next,
                None => return Ok(Vec::new()),
            }
            continue;
        };
        let entries = project_rows(&rows, turns_before(pool, session_id, first).await?);
        if !entries.is_empty() {
            return Ok(entries);
        }
        scan = scan.from_position(match scan {
            Scan::After(_) => last.position(),
            Scan::Before(_) => first.position(),
        });
    }
}

/// The first of the session's newest entries whose text holds `needle`, which
/// is in lower case. Looks through fewer rows than a page, because one search
/// reads many sessions.
pub(crate) async fn find_in_journal(
    pool: &PgPool,
    session_id: Uuid,
    needle: &str,
) -> Result<Option<ApiProjectedJournalEntry>, RuntimeError> {
    let find = |entries: Vec<(ApiProjectedJournalEntry, i64)>| {
        entries.into_iter().map(|(entry, _)| entry).find(|entry| {
            entry
                .text
                .as_ref()
                .is_some_and(|text| text.to_lowercase().contains(needle))
        })
    };
    let rows = Scan::Before(None)
        .rows(pool, session_id, MAX_PAGE_ENTRIES, MAX_SEARCHED_ROWS)
        .await?;
    let Some(first) = rows.first() else {
        return Ok(None);
    };
    // The turns are counted only for a hit.
    if find(project_rows(&rows, Turns::default())).is_none() {
        return Ok(None);
    }
    let turns = turns_before(pool, session_id, first).await?;
    Ok(find(project_rows(&rows, turns)))
}

/// One page of the session's journal, oldest entry first.
pub(crate) async fn load_projected_journal(
    pool: &PgPool,
    session_id: Uuid,
    page: JournalPage,
) -> Result<Vec<ApiProjectedJournalEntry>, RuntimeError> {
    let entries = load_entries(pool, session_id, page).await?;
    Ok(entries.into_iter().map(|(entry, _)| entry).collect())
}

/// The session's newest journal entries as `rox.agent-traces` reads them. A turn
/// whose start is before the page is left out, so an export never replaces a whole
/// turn with its end.
pub(crate) async fn load_trace_journal(
    pool: &PgPool,
    session_id: Uuid,
) -> Result<Vec<TracesJournalEntry>, RuntimeError> {
    let mut entries = load_entries(pool, session_id, JournalPage::default()).await?;
    if let Some((first, _)) = entries.first()
        && first.kind != "user_prompt"
        && entries.iter().any(|(entry, _)| entry.turn != first.turn)
    {
        let cut = first.turn;
        entries.retain(|(entry, _)| entry.turn != cut);
    }
    Ok(entries
        .into_iter()
        .map(|(entry, at_ms)| entry.into_trace(at_ms))
        .collect())
}

/// `sessions.plan`: the session's latest plan and how many turns it has had.
pub(crate) async fn load_session_plan(
    pool: &PgPool,
    session_id: Uuid,
) -> Result<Value, RuntimeError> {
    let turn = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM agent_session_log
         WHERE agent_session_id = $1
           AND direction = 'to_runtime'
           AND content->>'method' = 'session/prompt'",
    )
    .bind(session_id)
    .fetch_one(pool)
    .await
    .map_err(RuntimeError::db)?;
    let plan = sqlx::query_scalar::<_, Value>(
        "SELECT content #> '{params,update,entries}' FROM agent_session_log
         WHERE agent_session_id = $1
           AND direction = 'to_server'
           AND content->>'method' = 'session/update'
           AND content #>> '{params,update,sessionUpdate}' = 'plan'
           AND jsonb_typeof(content #> '{params,update,entries}') = 'array'
         ORDER BY created_at DESC, id DESC
         LIMIT 1",
    )
    .bind(session_id)
    .fetch_optional(pool)
    .await
    .map_err(RuntimeError::db)?;
    let entries: Vec<Value> = plan
        .as_ref()
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(index, item)| {
            let title = item
                .get("content")
                .or_else(|| item.get("title"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            let status = item
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("pending");
            json!({
                "key": format!("step-{}", index + 1),
                "title": scrub_text(title),
                "status": status,
            })
        })
        .collect();
    Ok(json!({
        "sessionId": session_id.to_string(),
        "turn": turn,
        "entries": entries,
    }))
}

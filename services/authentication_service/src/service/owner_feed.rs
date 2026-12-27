//! The owner's editing of the Rox feed: posts and their history, placement in
//! the feeds, sources, categories, moderation of the community and counters.
//!
//! Organization posts and private comments are never read here: people wrote
//! them for a closed circle that does not include the platform's owner. Audit
//! records name what changed, never the text.

use rox_feed::{FeedItemStatus, parse_feed_body, parse_feed_link, parse_feed_title};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

use super::owner_change::{Change, ChangeError};

mod read;

pub(crate) use read::{check, read};

const GROUPS: [&str; 4] = ["topic", "department", "industry", "everyday_life"];
const ROLES: [&str; 3] = ["rox", "external", "partner"];
const MAX_RANK: i32 = 1000;

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum FeedCommand {
    /// Create a draft under an id the client chose, or edit one of Rox's posts.
    SaveItem {
        item_id: Uuid,
        /// The revision being edited; absent for a new post.
        #[serde(default)]
        expected_revision: Option<i32>,
        source_id: Uuid,
        category_slug: String,
        title: String,
        summary: String,
        #[serde(default)]
        url: Option<String>,
        #[serde(default)]
        media_url: Option<String>,
    },
    SetStatus {
        item_id: Uuid,
        expected_revision: i32,
        status: FeedItemStatus,
    },
    SetPlacement {
        item_id: Uuid,
        expected_revision: i32,
        show_in_all: bool,
        show_in_own: bool,
        rank: i32,
    },
    /// Bring back the text of an earlier revision as a new one.
    RestoreRevision {
        item_id: Uuid,
        expected_revision: i32,
        revision: i32,
    },
    SaveSource {
        source_id: Uuid,
        #[serde(default)]
        expected_revision: Option<i32>,
        name: String,
        role: String,
        #[serde(default)]
        description: String,
        #[serde(default)]
        url: Option<String>,
        active: bool,
    },
    SaveCategory {
        slug: String,
        #[serde(default)]
        expected_revision: Option<i32>,
        group: String,
        #[serde(default)]
        label_ru: Option<String>,
        #[serde(default)]
        label_en: Option<String>,
        active: bool,
        position: i32,
    },
    SetCommentHidden {
        comment_id: Uuid,
        hidden: bool,
    },
    /// Set views, votes and reactions of one post, or of all, to zero.
    ResetCounters {
        #[serde(default)]
        item_id: Option<Uuid>,
    },
}

/// The editable part of a stored post.
#[derive(Clone, Debug, FromRow)]
struct Item {
    id: Uuid,
    source_type: String,
    editorial_source_id: Option<Uuid>,
    source_name: String,
    category_group: String,
    category_slug: String,
    title: String,
    summary: String,
    url: Option<String>,
    media_url: Option<String>,
    status: String,
    show_in_all: bool,
    show_in_own: bool,
    rank: i32,
    revision: i32,
}

impl Item {
    async fn lock(
        conn: &mut PgConnection,
        id: Uuid,
        expected_revision: i32,
    ) -> Result<Self, ChangeError> {
        let item: Self = sqlx::query_as(
            "SELECT id, source_type, editorial_source_id, source_name, category_group,
                    category_slug, title, summary, url, media_url, status, show_in_all,
                    show_in_own, rank, revision
             FROM feed_items WHERE id = $1 AND source_type <> 'org' FOR UPDATE",
        )
        .bind(id)
        .fetch_optional(conn)
        .await?
        .ok_or(ChangeError::Missing)?;
        if item.revision != expected_revision {
            return Err(ChangeError::Conflict);
        }
        Ok(item)
    }

    fn is_curated(&self) -> bool {
        self.source_type == "curated"
    }

    /// Refuses to rewrite what a person published under their own name.
    fn ensure_curated(&self) -> Result<(), ChangeError> {
        if self.is_curated() {
            Ok(())
        } else {
            Err(ChangeError::Forbidden)
        }
    }

    /// What the audit log keeps: state and placement, no text.
    fn state(&self) -> Value {
        json!({
            "revision": self.revision,
            "status": self.status,
            "show_in_all": self.show_in_all,
            "show_in_own": self.show_in_own,
            "rank": self.rank,
            "category_slug": self.category_slug,
            "source_id": self.editorial_source_id,
        })
    }

    /// What the post's history keeps. The text of a community post stays only
    /// where its author can change it.
    fn snapshot(&self) -> Value {
        let mut snapshot = self.state();
        if self.is_curated() {
            snapshot["title"] = json!(self.title);
            snapshot["summary"] = json!(self.summary);
            snapshot["url"] = json!(self.url);
            snapshot["media_url"] = json!(self.media_url);
        }
        snapshot
    }

    fn changed_fields(&self, before: &Self) -> Vec<&'static str> {
        [
            ("title", self.title != before.title),
            ("summary", self.summary != before.summary),
            ("url", self.url != before.url),
            ("media_url", self.media_url != before.media_url),
            (
                "source",
                self.editorial_source_id != before.editorial_source_id,
            ),
            ("category", self.category_slug != before.category_slug),
            ("status", self.status != before.status),
            ("show_in_all", self.show_in_all != before.show_in_all),
            ("show_in_own", self.show_in_own != before.show_in_own),
            ("rank", self.rank != before.rank),
        ]
        .into_iter()
        .filter_map(|(field, changed)| changed.then_some(field))
        .collect()
    }
}

/// A stored revision's text, as [`Item::snapshot`] wrote it.
#[derive(Deserialize)]
struct SavedText {
    title: String,
    summary: String,
    url: Option<String>,
    media_url: Option<String>,
    category_slug: String,
    source_id: Option<Uuid>,
}

pub(crate) enum Prepared {
    Item(Box<ItemChange>),
    Source(SourceChange),
    Category(CategoryChange),
    CommentHidden { comment_id: Uuid, hidden: bool },
    ResetCounters { item_id: Option<Uuid> },
}

pub(crate) struct ItemChange {
    action: &'static str,
    before: Option<Item>,
    after: Item,
}

pub(crate) struct SourceChange {
    id: Uuid,
    name: String,
    role: String,
    description: String,
    url: Option<String>,
    active: bool,
}

pub(crate) struct CategoryChange {
    slug: String,
    group: String,
    label_ru: Option<String>,
    label_en: Option<String>,
    active: bool,
    position: i32,
}

pub(crate) async fn prepare(
    conn: &mut PgConnection,
    input: &Value,
) -> Result<(Change, Prepared), ChangeError> {
    match FeedCommand::deserialize(input).map_err(|_| ChangeError::Invalid)? {
        FeedCommand::SaveItem {
            item_id,
            expected_revision,
            source_id,
            category_slug,
            title,
            summary,
            url,
            media_url,
        } => {
            let text = SavedText {
                title: parse_feed_title(&title).map_err(|_| ChangeError::Invalid)?,
                summary: parse_feed_body(&summary).map_err(|_| ChangeError::Invalid)?,
                url: link(url)?,
                media_url: link(media_url)?,
                category_slug,
                source_id: Some(source_id),
            };
            let (action, before) = match expected_revision {
                Some(revision) => {
                    let item = Item::lock(conn, item_id, revision).await?;
                    item.ensure_curated()?;
                    ("edit", Some(item))
                }
                None => {
                    ensure_new(
                        conn,
                        "SELECT EXISTS(SELECT 1 FROM feed_items WHERE id = $1)",
                        item_id,
                    )
                    .await?;
                    ("create", None)
                }
            };
            let base = before.clone().unwrap_or_else(|| new_draft(item_id));
            let after = with_text(conn, base, text).await?;
            item_change(action, before, after)
        }
        FeedCommand::SetStatus {
            item_id,
            expected_revision,
            status,
        } => {
            let before = Item::lock(conn, item_id, expected_revision).await?;
            let current = FeedItemStatus::parse(&before.status).ok_or(ChangeError::Conflict)?;
            if !current.may_become(status) {
                return Err(ChangeError::Conflict);
            }
            let after = Item {
                status: status.as_str().to_owned(),
                ..before.clone()
            };
            let action = match status {
                FeedItemStatus::Published => "publish",
                FeedItemStatus::Archived => "archive",
                FeedItemStatus::Unpublished if current == FeedItemStatus::Archived => "unarchive",
                FeedItemStatus::Unpublished | FeedItemStatus::Draft => "unpublish",
            };
            item_change(action, Some(before), after)
        }
        FeedCommand::SetPlacement {
            item_id,
            expected_revision,
            show_in_all,
            show_in_own,
            rank,
        } => {
            if !(0..=MAX_RANK).contains(&rank) {
                return Err(ChangeError::Invalid);
            }
            let before = Item::lock(conn, item_id, expected_revision).await?;
            let after = Item {
                show_in_all,
                show_in_own,
                rank,
                ..before.clone()
            };
            item_change("place", Some(before), after)
        }
        FeedCommand::RestoreRevision {
            item_id,
            expected_revision,
            revision,
        } => {
            let before = Item::lock(conn, item_id, expected_revision).await?;
            before.ensure_curated()?;
            let snapshot: Value = sqlx::query_scalar(
                "SELECT snapshot FROM feed_item_revisions WHERE item_id = $1 AND revision = $2",
            )
            .bind(item_id)
            .bind(revision)
            .fetch_optional(&mut *conn)
            .await?
            .ok_or(ChangeError::Missing)?;
            let text = SavedText::deserialize(snapshot).map_err(|_| ChangeError::Conflict)?;
            let after = with_text(conn, before.clone(), text).await?;
            item_change("restore", Some(before), after)
        }
        FeedCommand::SaveSource {
            source_id,
            expected_revision,
            name,
            role,
            description,
            url,
            active,
        } => {
            let name = bounded(&name, 1, 120)?;
            let description = bounded(&description, 0, 500)?;
            if source_id.is_nil() || !ROLES.contains(&role.as_str()) {
                return Err(ChangeError::Invalid);
            }
            let before = match expected_revision {
                Some(revision) => Some(
                    current_state(
                        conn,
                        "SELECT revision, jsonb_build_object('name', name, 'role', role,
                                'active', active, 'revision', revision)
                         FROM feed_sources WHERE id = $1::uuid FOR UPDATE",
                        &source_id.to_string(),
                        revision,
                    )
                    .await?,
                ),
                None => {
                    ensure_new(
                        conn,
                        "SELECT EXISTS(SELECT 1 FROM feed_sources WHERE id = $1)",
                        source_id,
                    )
                    .await?;
                    None
                }
            };
            let revision = expected_revision.unwrap_or(0) + 1;
            Ok((
                Change {
                    target: source_id,
                    before: json!(before),
                    after: json!({"name": name, "role": role, "active": active, "revision": revision}),
                },
                Prepared::Source(SourceChange {
                    id: source_id,
                    name,
                    role,
                    description,
                    url: link(url)?,
                    active,
                }),
            ))
        }
        FeedCommand::SaveCategory {
            slug,
            expected_revision,
            group,
            label_ru,
            label_en,
            active,
            position,
        } => {
            let slug_ok = (1..=48).contains(&slug.len())
                && slug
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
            if !slug_ok || !GROUPS.contains(&group.as_str()) || !(0..=10_000).contains(&position) {
                return Err(ChangeError::Invalid);
            }
            let label = |raw: Option<String>| {
                raw.filter(|label| !label.trim().is_empty())
                    .map(|label| bounded(&label, 1, 80))
                    .transpose()
            };
            let (label_ru, label_en) = (label(label_ru)?, label(label_en)?);
            let before = match expected_revision {
                Some(revision) => Some(
                    current_state(
                        conn,
                        "SELECT revision, jsonb_build_object('slug', slug, 'group', category_group,
                                'label_ru', label_ru, 'label_en', label_en, 'active', active,
                                'position', position, 'revision', revision)
                         FROM feed_categories WHERE slug = $1 FOR UPDATE",
                        &slug,
                        revision,
                    )
                    .await?,
                ),
                None => {
                    // Only a built-in category has names in the app itself.
                    if label_ru.is_none() {
                        return Err(ChangeError::Invalid);
                    }
                    let taken: bool = sqlx::query_scalar(
                        "SELECT EXISTS(SELECT 1 FROM feed_categories WHERE slug = $1)",
                    )
                    .bind(&slug)
                    .fetch_one(&mut *conn)
                    .await?;
                    if taken {
                        return Err(ChangeError::Conflict);
                    }
                    None
                }
            };
            Ok((
                Change {
                    target: named_target(&format!("category:{slug}")),
                    before: json!(before),
                    after: json!({
                        "slug": slug, "group": group, "label_ru": label_ru, "label_en": label_en,
                        "active": active, "position": position,
                        "revision": expected_revision.unwrap_or(0) + 1,
                    }),
                },
                Prepared::Category(CategoryChange {
                    slug,
                    group,
                    label_ru,
                    label_en,
                    active,
                    position,
                }),
            ))
        }
        FeedCommand::SetCommentHidden { comment_id, hidden } => {
            let was_hidden: bool = sqlx::query_scalar(
                "SELECT c.hidden_at IS NOT NULL
                 FROM feed_comments c JOIN feed_items i ON i.id = c.item_id
                 WHERE c.id = $1 AND c.visibility = 'public' AND i.source_type <> 'org'
                 FOR UPDATE OF c",
            )
            .bind(comment_id)
            .fetch_optional(&mut *conn)
            .await?
            .ok_or(ChangeError::Missing)?;
            if was_hidden == hidden {
                return Err(ChangeError::Conflict);
            }
            Ok((
                Change {
                    target: comment_id,
                    before: json!({"hidden": was_hidden}),
                    after: json!({"hidden": hidden}),
                },
                Prepared::CommentHidden { comment_id, hidden },
            ))
        }
        FeedCommand::ResetCounters { item_id } => {
            if let Some(id) = item_id {
                let known: bool = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT 1 FROM feed_items WHERE id = $1 AND source_type <> 'org')",
                )
                .bind(id)
                .fetch_one(&mut *conn)
                .await?;
                if !known {
                    return Err(ChangeError::Missing);
                }
            }
            let scope = if item_id.is_some() { "post" } else { "all" };
            // Readers keep voting between the preview and the signature, so the
            // preview names the scope and the receipt the numbers cleared.
            Ok((
                Change {
                    target: item_id.unwrap_or_else(|| named_target("counters")),
                    before: json!({"scope": scope}),
                    after: json!({"scope": scope, "views": 0, "votes": 0, "reactions": 0}),
                },
                Prepared::ResetCounters { item_id },
            ))
        }
    }
}

fn new_draft(id: Uuid) -> Item {
    Item {
        id,
        source_type: "curated".to_owned(),
        editorial_source_id: None,
        source_name: String::new(),
        category_group: String::new(),
        category_slug: String::new(),
        title: String::new(),
        summary: String::new(),
        url: None,
        media_url: None,
        status: FeedItemStatus::Draft.as_str().to_owned(),
        show_in_all: true,
        show_in_own: true,
        rank: 0,
        revision: 0,
    }
}

/// Puts `text` into `item`, refusing a source or category no longer in use
/// unless the post already has it.
async fn with_text(
    conn: &mut PgConnection,
    mut item: Item,
    text: SavedText,
) -> Result<Item, ChangeError> {
    let source_id = text.source_id.ok_or(ChangeError::Invalid)?;
    let (source_name, source_active): (String, bool) =
        sqlx::query_as("SELECT name, active FROM feed_sources WHERE id = $1")
            .bind(source_id)
            .fetch_optional(&mut *conn)
            .await?
            .ok_or(ChangeError::Missing)?;
    let (group, category_active): (String, bool) =
        sqlx::query_as("SELECT category_group, active FROM feed_categories WHERE slug = $1")
            .bind(&text.category_slug)
            .fetch_optional(conn)
            .await?
            .ok_or(ChangeError::Missing)?;
    if (!source_active && item.editorial_source_id != Some(source_id))
        || (!category_active && item.category_slug != text.category_slug)
    {
        return Err(ChangeError::Conflict);
    }
    item.editorial_source_id = Some(source_id);
    item.source_name = source_name;
    item.category_group = group;
    item.category_slug = text.category_slug;
    item.title = text.title;
    item.summary = text.summary;
    item.url = text.url;
    item.media_url = text.media_url;
    Ok(item)
}

fn item_change(
    action: &'static str,
    before: Option<Item>,
    mut after: Item,
) -> Result<(Change, Prepared), ChangeError> {
    if after.id.is_nil() {
        return Err(ChangeError::Invalid);
    }
    let changed = match &before {
        Some(before) => after.changed_fields(before),
        None => vec!["title", "summary", "url", "media_url", "source", "category"],
    };
    if changed.is_empty() {
        return Err(ChangeError::Invalid);
    }
    after.revision += 1;
    let mut state = after.state();
    state["changed"] = json!(changed);
    Ok((
        Change {
            target: after.id,
            before: before.as_ref().map_or(Value::Null, Item::state),
            after: state,
        },
        Prepared::Item(Box::new(ItemChange {
            action,
            before,
            after,
        })),
    ))
}

fn bounded(raw: &str, min: usize, max: usize) -> Result<String, ChangeError> {
    let text = raw.trim();
    if (min..=max).contains(&text.chars().count()) {
        Ok(text.to_owned())
    } else {
        Err(ChangeError::Invalid)
    }
}

/// A web address, or none for an empty field.
fn link(raw: Option<String>) -> Result<Option<String>, ChangeError> {
    raw.as_deref()
        .map(str::trim)
        .filter(|raw| !raw.is_empty())
        .map(|raw| parse_feed_link(raw).map(String::from))
        .transpose()
        .map_err(|_| ChangeError::Invalid)
}

/// A stable audit target for something without an id of its own.
fn named_target(name: &str) -> Uuid {
    Uuid::new_v5(&Uuid::NAMESPACE_OID, format!("rox-feed:{name}").as_bytes())
}

async fn ensure_new(
    conn: &mut PgConnection,
    exists: &'static str,
    id: Uuid,
) -> Result<(), ChangeError> {
    let taken: bool = sqlx::query_scalar(exists).bind(id).fetch_one(conn).await?;
    if taken {
        return Err(ChangeError::Conflict);
    }
    Ok(())
}

/// Locks a source or category and returns what the audit log keeps of it.
async fn current_state(
    conn: &mut PgConnection,
    select: &'static str,
    key: &str,
    expected_revision: i32,
) -> Result<Value, ChangeError> {
    let (revision, state): (i32, Value) = sqlx::query_as(select)
        .bind(key)
        .fetch_optional(conn)
        .await?
        .ok_or(ChangeError::Missing)?;
    if revision != expected_revision {
        return Err(ChangeError::Conflict);
    }
    Ok(state)
}

impl Prepared {
    pub(crate) async fn apply(
        self,
        conn: &mut PgConnection,
        owner: Uuid,
        command_id: Uuid,
    ) -> Result<Value, ChangeError> {
        match self {
            Self::Item(change) => change.apply(conn, owner, command_id).await,
            Self::Source(source) => source.apply(conn).await,
            Self::Category(category) => category.apply(conn).await,
            Self::CommentHidden { comment_id, hidden } => {
                sqlx::query(
                    "UPDATE feed_comments SET hidden_at = CASE WHEN $2 THEN now() END WHERE id = $1",
                )
                .bind(comment_id)
                .bind(hidden)
                .execute(conn)
                .await?;
                Ok(json!({"comment_id": comment_id, "hidden": hidden}))
            }
            Self::ResetCounters { item_id } => reset_counters(conn, item_id).await,
        }
    }
}

impl ItemChange {
    async fn apply(
        self,
        conn: &mut PgConnection,
        owner: Uuid,
        command_id: Uuid,
    ) -> Result<Value, ChangeError> {
        let Self {
            action,
            before,
            after,
        } = self;
        // A post from before this screen has no history yet; keep its state so
        // the first edit can be undone.
        if let Some(before) = &before {
            save_revision(conn, before, "baseline", owner, command_id).await?;
        }
        let domain = after
            .url
            .as_deref()
            .and_then(|url| parse_feed_link(url).ok())
            .and_then(|url| url.host_str().map(str::to_owned))
            .unwrap_or_else(|| "rox.one".to_owned());
        if before.is_none() {
            sqlx::query(
                "INSERT INTO feed_items (id, source_type, source_name, domain, category_group,
                                         category_slug, title, summary, author_name, status)
                 VALUES ($1, 'curated', $2, $3, $4, $5, $6, $7, $2, 'draft')",
            )
            .bind(after.id)
            .bind(&after.source_name)
            .bind(&domain)
            .bind(&after.category_group)
            .bind(&after.category_slug)
            .bind(&after.title)
            .bind(&after.summary)
            .execute(&mut *conn)
            .await?;
        }
        // A community post keeps its author's text, name and link. A post put
        // back after being withdrawn keeps its place in time.
        let updated = sqlx::query(
            "UPDATE feed_items SET
                 status = $2, show_in_all = $3, show_in_own = $4, rank = $5, revision = $6,
                 updated_at = now(),
                 published_at = CASE WHEN status = 'draft' THEN now() ELSE published_at END,
                 editorial_source_id = $7,
                 source_name = CASE WHEN source_type = 'curated' THEN $8 ELSE source_name END,
                 author_name = CASE WHEN source_type = 'curated' THEN $8 ELSE author_name END,
                 domain = CASE WHEN source_type = 'curated' THEN $9 ELSE domain END,
                 category_group = $10, category_slug = $11, title = $12, summary = $13,
                 url = $14, media_url = $15
             WHERE id = $1",
        )
        .bind(after.id)
        .bind(&after.status)
        .bind(after.show_in_all)
        .bind(after.show_in_own)
        .bind(after.rank)
        .bind(after.revision)
        .bind(after.editorial_source_id)
        .bind(&after.source_name)
        .bind(&domain)
        .bind(&after.category_group)
        .bind(&after.category_slug)
        .bind(&after.title)
        .bind(&after.summary)
        .bind(&after.url)
        .bind(&after.media_url)
        .execute(&mut *conn)
        .await?;
        if updated.rows_affected() != 1 {
            return Err(ChangeError::Conflict);
        }
        save_revision(conn, &after, action, owner, command_id).await?;
        Ok(json!({
            "item_id": after.id,
            "revision": after.revision,
            "status": after.status,
        }))
    }
}

async fn save_revision(
    conn: &mut PgConnection,
    item: &Item,
    action: &str,
    owner: Uuid,
    command_id: Uuid,
) -> Result<(), ChangeError> {
    sqlx::query(
        "INSERT INTO feed_item_revisions
             (item_id, revision, action, snapshot, actor_account_id, command_id)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (item_id, revision) DO NOTHING",
    )
    .bind(item.id)
    .bind(item.revision)
    .bind(action)
    .bind(item.snapshot())
    .bind(owner)
    .bind(command_id)
    .execute(conn)
    .await?;
    Ok(())
}

impl SourceChange {
    async fn apply(self, conn: &mut PgConnection) -> Result<Value, ChangeError> {
        let revision: i32 = sqlx::query_scalar(
            "INSERT INTO feed_sources (id, name, role, description, url, active)
             VALUES ($1, $2, $3, $4, $5, $6)
             ON CONFLICT (id) DO UPDATE SET
                 name = EXCLUDED.name, role = EXCLUDED.role, description = EXCLUDED.description,
                 url = EXCLUDED.url, active = EXCLUDED.active,
                 revision = feed_sources.revision + 1, updated_at = now()
             RETURNING revision",
        )
        .bind(self.id)
        .bind(self.name)
        .bind(self.role)
        .bind(self.description)
        .bind(self.url)
        .bind(self.active)
        .fetch_one(conn)
        .await?;
        Ok(json!({"source_id": self.id, "revision": revision}))
    }
}

impl CategoryChange {
    async fn apply(self, conn: &mut PgConnection) -> Result<Value, ChangeError> {
        let revision: i32 = sqlx::query_scalar(
            "INSERT INTO feed_categories
                 (slug, category_group, label_ru, label_en, active, position)
             VALUES ($1, $2, $3, $4, $5, $6)
             ON CONFLICT (slug) DO UPDATE SET
                 category_group = EXCLUDED.category_group, label_ru = EXCLUDED.label_ru,
                 label_en = EXCLUDED.label_en, active = EXCLUDED.active,
                 position = EXCLUDED.position,
                 revision = feed_categories.revision + 1, updated_at = now()
             RETURNING revision",
        )
        .bind(&self.slug)
        .bind(self.group)
        .bind(self.label_ru)
        .bind(self.label_en)
        .bind(self.active)
        .bind(self.position)
        .fetch_one(conn)
        .await?;
        Ok(json!({"slug": self.slug, "revision": revision}))
    }
}

/// Clears the counters together with the records behind them; otherwise a
/// person's next vote would be counted as taking back one that is no longer in
/// the total. Comments and bookmarks stay.
async fn reset_counters(
    conn: &mut PgConnection,
    item_id: Option<Uuid>,
) -> Result<Value, ChangeError> {
    let (posts, views, votes): (i64, i64, i64) = sqlx::query_as(
        "WITH cleared AS (
             SELECT id, views_count, upvotes, downvotes FROM feed_items
             WHERE ($1::uuid IS NULL OR id = $1)
               AND (views_count > 0 OR upvotes > 0 OR downvotes > 0)
             ORDER BY id FOR UPDATE
         ), zeroed AS (
             UPDATE feed_items i SET views_count = 0, upvotes = 0, downvotes = 0
             FROM cleared c WHERE i.id = c.id
         )
         SELECT count(*), COALESCE(sum(views_count), 0)::bigint,
                COALESCE(sum(upvotes + downvotes), 0)::bigint
         FROM cleared",
    )
    .bind(item_id)
    .fetch_one(&mut *conn)
    .await?;
    let mut removed = [0; 3];
    for (count, delete) in removed.iter_mut().zip([
        "DELETE FROM feed_views WHERE $1::uuid IS NULL OR item_id = $1",
        "DELETE FROM feed_votes WHERE $1::uuid IS NULL OR item_id = $1",
        "DELETE FROM feed_reactions WHERE $1::uuid IS NULL OR item_id = $1",
    ]) {
        *count = sqlx::query(delete)
            .bind(item_id)
            .execute(&mut *conn)
            .await?
            .rows_affected();
    }
    Ok(json!({
        "posts": posts,
        "views": views,
        "votes": votes,
        "reactions": removed[2],
    }))
}

#[cfg(test)]
mod test;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

/// Maximum allowed character length for a custom channel tab title.
pub const MAX_TAB_TITLE_LEN: usize = 64;

/// Built-in and custom tab kinds supported in a channel header bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChannelTabKind {
    /// Built-in conversation timeline tab (always pinned at position `0`).
    Chat,
    /// Built-in shared files tab.
    Files,
    /// Built-in tasks tab.
    Tasks,
    /// Custom tab linking an internal document entity.
    Document,
    /// Custom tab linking an internal database entity.
    Database,
    /// Custom tab linking an external `http://` or `https://` URL.
    ExternalLink,
}

impl ChannelTabKind {
    /// Returns the persisted database string representation of this tab kind.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Chat => "chat",
            Self::Files => "files",
            Self::Tasks => "tasks",
            Self::Document => "document",
            Self::Database => "database",
            Self::ExternalLink => "external_link",
        }
    }

    /// Parses a persisted database string into a [`ChannelTabKind`].
    pub fn from_kind_str(value: &str) -> Result<Self, ChannelTabError> {
        match value {
            "chat" => Ok(Self::Chat),
            "files" => Ok(Self::Files),
            "tasks" => Ok(Self::Tasks),
            "document" => Ok(Self::Document),
            "database" => Ok(Self::Database),
            "external_link" => Ok(Self::ExternalLink),
            other => Err(ChannelTabError::InvalidKind(other.to_owned())),
        }
    }

    /// Returns `true` for built-in tabs (`Chat`, `Files`, `Tasks`).
    pub fn is_builtin(self) -> bool {
        matches!(self, Self::Chat | Self::Files | Self::Tasks)
    }
}

/// Persisted custom or built-in channel tab record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelTab {
    /// Unique tab identifier.
    pub id: Uuid,
    /// Channel owning this tab.
    pub channel_id: Uuid,
    /// Tab kind.
    pub kind: ChannelTabKind,
    /// Trimmed display title.
    pub title: String,
    /// Linked internal document or database ID, if applicable.
    pub target_entity_id: Option<Uuid>,
    /// Validated external URL, if applicable.
    pub target_url: Option<String>,
    /// Zero-based ordering position inside the channel tab bar.
    pub position: i32,
    /// User ID that created the tab.
    pub created_by: Uuid,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
}

/// Input payload for creating a channel tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateChannelTabInput {
    /// Channel that will own the new tab.
    pub channel_id: Uuid,
    /// Kind of tab to create.
    pub kind: ChannelTabKind,
    /// Requested display title (trimmed and validated on create).
    pub title: String,
    /// Linked internal document or database ID for entity tabs.
    pub target_entity_id: Option<Uuid>,
    /// External URL for `ExternalLink` tabs.
    pub target_url: Option<String>,
}

/// Membership role evaluated before mutating channel tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChannelTabRole {
    /// Channel owner.
    Owner,
    /// Channel or team administrator.
    Admin,
    /// Standard channel member.
    Member,
    /// Read-only guest.
    Guest,
}

/// Mutation action checked by [`authorize_tab_mutation`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TabMutationAction {
    /// Creating a new custom tab.
    Create,
    /// Reordering tabs inside a channel.
    Reorder,
    /// Deleting an existing custom tab.
    Delete {
        /// Whether the caller originally created the target tab.
        is_creator: bool,
    },
}

/// Errors returned by channel tab validation, authorization, and persistence helpers.
#[derive(Debug, Error)]
pub enum ChannelTabError {
    /// Title was empty or contained only whitespace.
    #[error("tab title cannot be empty")]
    EmptyTitle,
    /// Title exceeded [`MAX_TAB_TITLE_LEN`].
    #[error("tab title length {len} exceeds maximum of {max}")]
    TitleTooLong {
        /// Observed character length of the trimmed title.
        len: usize,
        /// Maximum permitted character length.
        max: usize,
    },
    /// External link tab did not specify a URL.
    #[error("external link tabs require a target URL")]
    MissingTargetUrl,
    /// URL did not use `http://` or `https://` or lacked a valid host.
    #[error("external link URL must use http:// or https:// and contain a valid host")]
    InvalidUrlScheme,
    /// Document or database tab did not specify a target entity ID.
    #[error("document and database tabs require a target entity ID")]
    MissingTargetEntity,
    /// Caller lacked permission for the requested mutation.
    #[error("caller is not authorized to perform this channel tab mutation")]
    Forbidden,
    /// Attempted to delete a built-in tab.
    #[error("built-in channel tabs cannot be deleted")]
    BuiltinTabCannotBeDeleted,
    /// Encountered an unrecognized tab kind value.
    #[error("unknown channel tab kind: {0}")]
    InvalidKind(String),
    /// Underlying database error.
    #[cfg(feature = "outbound")]
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

/// Validates that an external URL uses `http://` or `https://` with a non-empty host.
pub fn validate_safe_url(raw: &str) -> Result<String, ChannelTabError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
        return Err(ChannelTabError::InvalidUrlScheme);
    }

    let lowered = trimmed.to_ascii_lowercase();
    let rest = lowered
        .strip_prefix("https://")
        .or_else(|| lowered.strip_prefix("http://"))
        .ok_or(ChannelTabError::InvalidUrlScheme)?;

    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if host.is_empty() || host.starts_with(':') {
        return Err(ChannelTabError::InvalidUrlScheme);
    }

    Ok(trimmed.to_owned())
}

/// Validates and normalizes input before creating a channel tab.
pub fn validate_create_input(
    input: &CreateChannelTabInput,
) -> Result<CreateChannelTabInput, ChannelTabError> {
    let title = input.title.trim();
    if title.is_empty() {
        return Err(ChannelTabError::EmptyTitle);
    }
    let len = title.chars().count();
    if len > MAX_TAB_TITLE_LEN {
        return Err(ChannelTabError::TitleTooLong {
            len,
            max: MAX_TAB_TITLE_LEN,
        });
    }

    let target_url = match (input.kind, input.target_url.as_deref()) {
        (ChannelTabKind::ExternalLink, None) => return Err(ChannelTabError::MissingTargetUrl),
        (ChannelTabKind::ExternalLink, Some(url)) => Some(validate_safe_url(url)?),
        (_, Some(url)) => Some(validate_safe_url(url)?),
        (_, None) => None,
    };

    if matches!(
        input.kind,
        ChannelTabKind::Document | ChannelTabKind::Database
    ) && input.target_entity_id.is_none()
    {
        return Err(ChannelTabError::MissingTargetEntity);
    }

    Ok(CreateChannelTabInput {
        channel_id: input.channel_id,
        kind: input.kind,
        title: title.to_owned(),
        target_entity_id: input.target_entity_id,
        target_url,
    })
}

/// Checks channel membership and role before creating, reordering, or deleting tabs.
pub fn authorize_tab_mutation(
    is_channel_member: bool,
    role: ChannelTabRole,
    action: TabMutationAction,
) -> Result<(), ChannelTabError> {
    if !is_channel_member || matches!(role, ChannelTabRole::Guest) {
        return Err(ChannelTabError::Forbidden);
    }

    match action {
        TabMutationAction::Create | TabMutationAction::Reorder => Ok(()),
        TabMutationAction::Delete { is_creator } => {
            if matches!(role, ChannelTabRole::Owner | ChannelTabRole::Admin) || is_creator {
                Ok(())
            } else {
                Err(ChannelTabError::Forbidden)
            }
        }
    }
}

/// Pure reorder helper that keeps the built-in `Chat` tab pinned at position `0`.
///
/// Unknown and duplicate IDs in `ordered_ids` are ignored; tabs omitted from
/// `ordered_ids` retain their original relative order after the explicitly ordered tabs.
pub fn reorder_tabs(tabs: &[ChannelTab], ordered_ids: &[Uuid]) -> Vec<ChannelTab> {
    let mut chat_tabs = Vec::new();
    let mut movable = Vec::new();

    for tab in tabs {
        if tab.kind == ChannelTabKind::Chat {
            chat_tabs.push(tab.clone());
        } else {
            movable.push(tab.clone());
        }
    }

    let mut reordered = Vec::with_capacity(tabs.len());
    reordered.extend(chat_tabs);

    let mut used = vec![false; movable.len()];
    for id in ordered_ids {
        if let Some((idx, tab)) = movable
            .iter()
            .enumerate()
            .find(|(idx, tab)| !used[*idx] && tab.id == *id)
        {
            used[idx] = true;
            reordered.push(tab.clone());
        }
    }

    for (idx, tab) in movable.into_iter().enumerate() {
        if !used[idx] {
            reordered.push(tab);
        }
    }

    for (position, tab) in reordered.iter_mut().enumerate() {
        tab.position = i32::try_from(position).unwrap_or(i32::MAX);
    }

    reordered
}

#[cfg(feature = "outbound")]
fn row_to_channel_tab(row: &sqlx::postgres::PgRow) -> Result<ChannelTab, ChannelTabError> {
    use sqlx::Row;

    let kind_raw: String = row.try_get("kind")?;
    Ok(ChannelTab {
        id: row.try_get("id")?,
        channel_id: row.try_get("channel_id")?,
        kind: ChannelTabKind::from_kind_str(&kind_raw)?,
        title: row.try_get("title")?,
        target_entity_id: row.try_get("target_entity_id")?,
        target_url: row.try_get("target_url")?,
        position: row.try_get("position")?,
        created_by: row.try_get("created_by")?,
        created_at: row.try_get("created_at")?,
    })
}

/// Lists all tabs for a channel ordered by `position ASC, created_at ASC`.
#[cfg(feature = "outbound")]
pub async fn list_channel_tabs(
    pool: &sqlx::PgPool,
    channel_id: Uuid,
) -> Result<Vec<ChannelTab>, ChannelTabError> {
    let rows = sqlx::query(
        r#"
        SELECT id, channel_id, kind, title, target_entity_id, target_url, position, created_by, created_at
        FROM channel_tabs
        WHERE channel_id = $1
        ORDER BY position ASC, created_at ASC
        "#,
    )
    .bind(channel_id)
    .fetch_all(pool)
    .await?;

    rows.iter().map(row_to_channel_tab).collect()
}

/// Validates and inserts a new channel tab row.
#[cfg(feature = "outbound")]
pub async fn create_channel_tab(
    pool: &sqlx::PgPool,
    actor_id: Uuid,
    input: &CreateChannelTabInput,
    position: i32,
) -> Result<ChannelTab, ChannelTabError> {
    let validated = validate_create_input(input)?;
    let id = Uuid::new_v4();

    let row = sqlx::query(
        r#"
        INSERT INTO channel_tabs (id, channel_id, kind, title, target_entity_id, target_url, position, created_by)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        RETURNING id, channel_id, kind, title, target_entity_id, target_url, position, created_by, created_at
        "#,
    )
    .bind(id)
    .bind(validated.channel_id)
    .bind(validated.kind.as_str())
    .bind(validated.title)
    .bind(validated.target_entity_id)
    .bind(validated.target_url)
    .bind(position)
    .bind(actor_id)
    .fetch_one(pool)
    .await?;

    row_to_channel_tab(&row)
}

/// Reorders channel tabs in a transaction while keeping `Chat` pinned at position `0`.
#[cfg(feature = "outbound")]
pub async fn reorder_channel_tabs(
    pool: &sqlx::PgPool,
    channel_id: Uuid,
    ordered_ids: &[Uuid],
) -> Result<Vec<ChannelTab>, ChannelTabError> {
    let mut tx = pool.begin().await?;
    let rows = sqlx::query(
        r#"
        SELECT id, channel_id, kind, title, target_entity_id, target_url, position, created_by, created_at
        FROM channel_tabs
        WHERE channel_id = $1
        ORDER BY position ASC, created_at ASC
        "#,
    )
    .bind(channel_id)
    .fetch_all(&mut *tx)
    .await?;

    let current: Vec<ChannelTab> = rows
        .iter()
        .map(row_to_channel_tab)
        .collect::<Result<_, _>>()?;
    let next = reorder_tabs(&current, ordered_ids);

    for tab in &next {
        sqlx::query(
            r#"
            UPDATE channel_tabs
            SET position = $1
            WHERE id = $2 AND channel_id = $3
            "#,
        )
        .bind(tab.position)
        .bind(tab.id)
        .bind(channel_id)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    Ok(next)
}

/// Deletes a custom tab inside a channel. Returns `false` if no matching tab exists.
#[cfg(feature = "outbound")]
pub async fn delete_channel_tab(
    pool: &sqlx::PgPool,
    channel_id: Uuid,
    tab_id: Uuid,
) -> Result<bool, ChannelTabError> {
    let result = sqlx::query(
        r#"
        DELETE FROM channel_tabs
        WHERE id = $1 AND channel_id = $2
        "#,
    )
    .bind(tab_id)
    .bind(channel_id)
    .execute(pool)
    .await?;

    Ok(result.rows_affected() > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_tab(id: Uuid, kind: ChannelTabKind, title: &str, position: i32) -> ChannelTab {
        ChannelTab {
            id,
            channel_id: Uuid::nil(),
            kind,
            title: title.to_owned(),
            target_entity_id: None,
            target_url: None,
            position,
            created_by: Uuid::nil(),
            created_at: Utc::now(),
        }
    }

    #[test]
    fn validates_safe_external_urls() {
        assert_eq!(
            validate_safe_url("  https://example.com/docs?a=1#top  ").unwrap(),
            "https://example.com/docs?a=1#top"
        );
        assert_eq!(
            validate_safe_url("HTTP://internal.local:8080/board").unwrap(),
            "HTTP://internal.local:8080/board"
        );

        for bad in [
            "",
            "   ",
            "javascript:alert(1)",
            "data:text/html,<script>alert(1)</script>",
            "ftp://example.com/file",
            "file:///etc/passwd",
            "https://",
            "https://:8080/path",
            "https://example.com/has space",
        ] {
            assert!(
                matches!(validate_safe_url(bad), Err(ChannelTabError::InvalidUrlScheme)),
                "expected InvalidUrlScheme for {bad:?}"
            );
        }
    }

    #[test]
    fn validates_create_input_title_and_targets() {
        let channel_id = Uuid::new_v4();
        let doc_id = Uuid::new_v4();

        let empty = CreateChannelTabInput {
            channel_id,
            kind: ChannelTabKind::ExternalLink,
            title: "   ".to_owned(),
            target_entity_id: None,
            target_url: Some("https://example.com".to_owned()),
        };
        assert!(matches!(
            validate_create_input(&empty),
            Err(ChannelTabError::EmptyTitle)
        ));

        let exact = CreateChannelTabInput {
            channel_id,
            kind: ChannelTabKind::ExternalLink,
            title: "a".repeat(MAX_TAB_TITLE_LEN),
            target_entity_id: None,
            target_url: Some("https://example.com".to_owned()),
        };
        assert!(validate_create_input(&exact).is_ok());

        let too_long = CreateChannelTabInput {
            title: "a".repeat(MAX_TAB_TITLE_LEN + 1),
            ..exact.clone()
        };
        assert!(matches!(
            validate_create_input(&too_long),
            Err(ChannelTabError::TitleTooLong { len: 65, max: 64 })
        ));

        let missing_url = CreateChannelTabInput {
            channel_id,
            kind: ChannelTabKind::ExternalLink,
            title: "Spec".to_owned(),
            target_entity_id: None,
            target_url: None,
        };
        assert!(matches!(
            validate_create_input(&missing_url),
            Err(ChannelTabError::MissingTargetUrl)
        ));

        let missing_doc = CreateChannelTabInput {
            channel_id,
            kind: ChannelTabKind::Document,
            title: "PRD".to_owned(),
            target_entity_id: None,
            target_url: None,
        };
        assert!(matches!(
            validate_create_input(&missing_doc),
            Err(ChannelTabError::MissingTargetEntity)
        ));

        let valid_doc = CreateChannelTabInput {
            channel_id,
            kind: ChannelTabKind::Document,
            title: "  PRD  ".to_owned(),
            target_entity_id: Some(doc_id),
            target_url: None,
        };
        let normalized = validate_create_input(&valid_doc).unwrap();
        assert_eq!(normalized.title, "PRD");
        assert_eq!(normalized.target_entity_id, Some(doc_id));
    }

    #[test]
    fn reorder_keeps_chat_pinned_at_position_zero() {
        let chat_id = Uuid::new_v4();
        let files_id = Uuid::new_v4();
        let tasks_id = Uuid::new_v4();
        let custom_id = Uuid::new_v4();
        let unknown_id = Uuid::new_v4();

        let tabs = vec![
            make_tab(chat_id, ChannelTabKind::Chat, "Chat", 0),
            make_tab(files_id, ChannelTabKind::Files, "Files", 1),
            make_tab(tasks_id, ChannelTabKind::Tasks, "Tasks", 2),
            make_tab(custom_id, ChannelTabKind::Document, "Roadmap", 3),
        ];

        // Attempt to put custom and files ahead of chat, include duplicate and unknown IDs, omit tasks.
        let ordered = reorder_tabs(&tabs, &[custom_id, chat_id, unknown_id, files_id, custom_id]);
        let ids: Vec<Uuid> = ordered.iter().map(|tab| tab.id).collect();
        let positions: Vec<i32> = ordered.iter().map(|tab| tab.position).collect();

        assert_eq!(ids, vec![chat_id, custom_id, files_id, tasks_id]);
        assert_eq!(positions, vec![0, 1, 2, 3]);
    }

    #[test]
    fn authorization_enforces_membership_and_role() {
        assert!(matches!(
            authorize_tab_mutation(false, ChannelTabRole::Owner, TabMutationAction::Create),
            Err(ChannelTabError::Forbidden)
        ));
        assert!(matches!(
            authorize_tab_mutation(true, ChannelTabRole::Guest, TabMutationAction::Create),
            Err(ChannelTabError::Forbidden)
        ));
        assert!(
            authorize_tab_mutation(true, ChannelTabRole::Member, TabMutationAction::Create).is_ok()
        );
        assert!(
            authorize_tab_mutation(true, ChannelTabRole::Member, TabMutationAction::Reorder)
                .is_ok()
        );
        assert!(
            authorize_tab_mutation(
                true,
                ChannelTabRole::Member,
                TabMutationAction::Delete { is_creator: true }
            )
            .is_ok()
        );
        assert!(matches!(
            authorize_tab_mutation(
                true,
                ChannelTabRole::Member,
                TabMutationAction::Delete { is_creator: false }
            ),
            Err(ChannelTabError::Forbidden)
        ));
        assert!(
            authorize_tab_mutation(
                true,
                ChannelTabRole::Admin,
                TabMutationAction::Delete { is_creator: false }
            )
            .is_ok()
        );
        assert!(
            authorize_tab_mutation(
                true,
                ChannelTabRole::Owner,
                TabMutationAction::Delete { is_creator: false }
            )
            .is_ok()
        );
    }

    #[test]
    fn tab_kind_round_trips() {
        for kind in [
            ChannelTabKind::Chat,
            ChannelTabKind::Files,
            ChannelTabKind::Tasks,
            ChannelTabKind::Document,
            ChannelTabKind::Database,
            ChannelTabKind::ExternalLink,
        ] {
            assert_eq!(ChannelTabKind::from_kind_str(kind.as_str()).unwrap(), kind);
        }
        assert!(matches!(
            ChannelTabKind::from_kind_str("unknown"),
            Err(ChannelTabError::InvalidKind(_))
        ));
    }
}

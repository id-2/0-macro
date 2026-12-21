//! GraphQL transport adapter and Postgres service for custom channel tabs.
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_graphql::{Context, ErrorExtensions, ID, InputObject, Object, SimpleObject};
use channels::domain::channel_tabs::{
    ChannelTab, ChannelTabError, ChannelTabKind, CreateChannelTabInput as DomainCreateInput,
    reorder_tabs as domain_reorder_tabs, validate_create_input,
};
use chrono::Utc;
use sqlx::{PgPool, Row};
use uuid::Uuid;

/// GraphQL representation of a built-in or custom channel tab.
#[derive(SimpleObject, Clone, Debug)]
pub struct GraphqlChannelTab {
    /// Stable identifier of this channel tab.
    pub id: ID,
    /// Owning channel identifier.
    pub channel_id: ID,
    /// Kind string (`chat`, `files`, `tasks`, `document`, `database`, `external_link`).
    pub kind: String,
    /// Trimmed display label.
    pub title: String,
    /// Linked internal document or database ID, if present.
    pub target_entity_id: Option<ID>,
    /// Validated external URL (`http://` or `https://`), if present.
    pub target_url: Option<String>,
    /// Zero-based ordering position inside the channel tab bar.
    pub position: i32,
    /// User identifier that created the tab.
    pub created_by: ID,
    /// Creation timestamp in RFC 3339 format.
    pub created_at: String,
}

impl From<ChannelTab> for GraphqlChannelTab {
    fn from(tab: ChannelTab) -> Self {
        Self {
            id: tab.id.into(),
            channel_id: tab.channel_id.into(),
            kind: tab.kind.as_str().to_owned(),
            title: tab.title,
            target_entity_id: tab.target_entity_id.map(Into::into),
            target_url: tab.target_url,
            position: tab.position,
            created_by: tab.created_by.into(),
            created_at: tab.created_at.to_rfc3339(),
        }
    }
}

/// Input payload for creating a custom channel tab.
#[derive(InputObject)]
pub struct CreateChannelTabInput {
    /// Target channel identifier.
    pub channel_id: ID,
    /// Kind string (`document`, `database`, or `external_link`).
    pub kind: String,
    /// Display title (trimmed and validated).
    pub title: String,
    /// Optional linked entity identifier.
    pub target_entity_id: Option<ID>,
    /// Optional external URL.
    pub target_url: Option<String>,
}

/// Input payload for reordering tabs in a channel.
#[derive(InputObject)]
pub struct ReorderChannelTabsInput {
    /// Target channel identifier.
    pub channel_id: ID,
    /// Desired tab identifiers in display order.
    pub ordered_ids: Vec<ID>,
}

/// Domain port for persisting custom channel tabs.
#[async_graphql::async_trait::async_trait]
pub trait ChannelTabsApi: Send + Sync {
    /// List all tabs for a channel ordered by `position ASC, created_at ASC`.
    async fn list_tabs(&self, channel_id: Uuid) -> Result<Vec<ChannelTab>, ChannelTabError>;

    /// Validate and insert a new channel tab.
    async fn create_tab(
        &self,
        viewer_id: Uuid,
        input: DomainCreateInput,
    ) -> Result<ChannelTab, ChannelTabError>;

    /// Reorder tabs while keeping built-in `chat` pinned at position `0`.
    async fn reorder_tabs(
        &self,
        channel_id: Uuid,
        ordered_ids: Vec<Uuid>,
    ) -> Result<Vec<ChannelTab>, ChannelTabError>;

    /// Delete a custom (non-built-in) tab.
    async fn delete_tab(&self, channel_id: Uuid, tab_id: Uuid) -> Result<bool, ChannelTabError>;
}

/// Postgres-backed implementation of [`ChannelTabsApi`] using non-macro SQLx queries.
pub struct PgChannelTabsService {
    /// Primary database connection pool.
    pool: PgPool,
}

impl PgChannelTabsService {
    /// Construct a Postgres channel tabs service.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// Map a Postgres row into a domain [`ChannelTab`].
fn row_to_tab(row: &sqlx::postgres::PgRow) -> Result<ChannelTab, ChannelTabError> {
    let kind_raw: String = row
        .try_get("kind")
        .map_err(|e| ChannelTabError::InvalidKind(e.to_string()))?;
    Ok(ChannelTab {
        id: row
            .try_get("id")
            .map_err(|e| ChannelTabError::InvalidKind(e.to_string()))?,
        channel_id: row
            .try_get("channel_id")
            .map_err(|e| ChannelTabError::InvalidKind(e.to_string()))?,
        kind: ChannelTabKind::from_kind_str(&kind_raw)?,
        title: row
            .try_get("title")
            .map_err(|e| ChannelTabError::InvalidKind(e.to_string()))?,
        target_entity_id: row
            .try_get("target_entity_id")
            .map_err(|e| ChannelTabError::InvalidKind(e.to_string()))?,
        target_url: row
            .try_get("target_url")
            .map_err(|e| ChannelTabError::InvalidKind(e.to_string()))?,
        position: row
            .try_get("position")
            .map_err(|e| ChannelTabError::InvalidKind(e.to_string()))?,
        created_by: row
            .try_get("created_by")
            .map_err(|e| ChannelTabError::InvalidKind(e.to_string()))?,
        created_at: row
            .try_get("created_at")
            .map_err(|e| ChannelTabError::InvalidKind(e.to_string()))?,
    })
}

/// Map a domain error to a structured GraphQL error.
fn map_tab_error(err: ChannelTabError) -> async_graphql::Error {
    let code = match err {
        ChannelTabError::Forbidden => "FORBIDDEN",
        ChannelTabError::EmptyTitle
        | ChannelTabError::TitleTooLong { .. }
        | ChannelTabError::MissingTargetUrl
        | ChannelTabError::InvalidUrlScheme
        | ChannelTabError::MissingTargetEntity
        | ChannelTabError::BuiltinTabCannotBeDeleted
        | ChannelTabError::InvalidKind(_) => "INVALID",
        _ => "INTERNAL",
    };
    async_graphql::Error::new(err.to_string()).extend_with(|_, ext| ext.set("code", code))
}

/// Parse a GraphQL ID into a UUID.
fn parse_uuid(id: &ID, label: &str) -> async_graphql::Result<Uuid> {
    Uuid::parse_str(id.as_str()).map_err(|_| {
        async_graphql::Error::new(format!("invalid {label} ID"))
            .extend_with(|_, ext| ext.set("code", "INVALID"))
    })
}

#[async_graphql::async_trait::async_trait]
impl ChannelTabsApi for PgChannelTabsService {
    async fn list_tabs(&self, channel_id: Uuid) -> Result<Vec<ChannelTab>, ChannelTabError> {
        let rows = sqlx::query(
            r#"
            SELECT id, channel_id, kind, title, target_entity_id, target_url, position, created_by, created_at
            FROM channel_tabs
            WHERE channel_id = $1
            ORDER BY position ASC, created_at ASC
            "#,
        )
        .bind(channel_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ChannelTabError::InvalidKind(e.to_string()))?;

        rows.iter().map(row_to_tab).collect()
    }

    async fn create_tab(
        &self,
        viewer_id: Uuid,
        input: DomainCreateInput,
    ) -> Result<ChannelTab, ChannelTabError> {
        let validated = validate_create_input(&input)?;
        let next_pos: i32 = sqlx::query_scalar(
            "SELECT COALESCE(MAX(position) + 1, 0) FROM channel_tabs WHERE channel_id = $1",
        )
        .bind(validated.channel_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| ChannelTabError::InvalidKind(e.to_string()))?;

        let tab = ChannelTab {
            id: Uuid::now_v7(),
            channel_id: validated.channel_id,
            kind: validated.kind,
            title: validated.title,
            target_entity_id: validated.target_entity_id,
            target_url: validated.target_url,
            position: next_pos,
            created_by: viewer_id,
            created_at: Utc::now(),
        };

        sqlx::query(
            r#"
            INSERT INTO channel_tabs (
                id, channel_id, kind, title, target_entity_id, target_url, position, created_by, created_at
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            "#,
        )
        .bind(tab.id)
        .bind(tab.channel_id)
        .bind(tab.kind.as_str())
        .bind(&tab.title)
        .bind(tab.target_entity_id)
        .bind(&tab.target_url)
        .bind(tab.position)
        .bind(tab.created_by)
        .bind(tab.created_at)
        .execute(&self.pool)
        .await
        .map_err(|e| ChannelTabError::InvalidKind(e.to_string()))?;

        Ok(tab)
    }

    async fn reorder_tabs(
        &self,
        channel_id: Uuid,
        ordered_ids: Vec<Uuid>,
    ) -> Result<Vec<ChannelTab>, ChannelTabError> {
        let existing = self.list_tabs(channel_id).await?;
        let reordered = domain_reorder_tabs(&existing, &ordered_ids);

        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| ChannelTabError::InvalidKind(e.to_string()))?;

        for tab in &reordered {
            sqlx::query("UPDATE channel_tabs SET position = $1 WHERE id = $2 AND channel_id = $3")
                .bind(tab.position)
                .bind(tab.id)
                .bind(channel_id)
                .execute(&mut *tx)
                .await
                .map_err(|e| ChannelTabError::InvalidKind(e.to_string()))?;
        }

        tx.commit()
            .await
            .map_err(|e| ChannelTabError::InvalidKind(e.to_string()))?;

        Ok(reordered)
    }

    async fn delete_tab(&self, channel_id: Uuid, tab_id: Uuid) -> Result<bool, ChannelTabError> {
        let row = sqlx::query("SELECT kind FROM channel_tabs WHERE id = $1 AND channel_id = $2")
            .bind(tab_id)
            .bind(channel_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| ChannelTabError::InvalidKind(e.to_string()))?;

        let Some(row) = row else {
            return Ok(false);
        };
        let kind_raw: String = row
            .try_get("kind")
            .map_err(|e| ChannelTabError::InvalidKind(e.to_string()))?;
        if ChannelTabKind::from_kind_str(&kind_raw)?.is_builtin() {
            return Err(ChannelTabError::BuiltinTabCannotBeDeleted);
        }

        let res = sqlx::query("DELETE FROM channel_tabs WHERE id = $1 AND channel_id = $2")
            .bind(tab_id)
            .bind(channel_id)
            .execute(&self.pool)
            .await
            .map_err(|e| ChannelTabError::InvalidKind(e.to_string()))?;

        Ok(res.rows_affected() > 0)
    }
}

/// In-memory [`ChannelTabsApi`] implementation for unit and schema tests.
#[derive(Default)]
pub struct InMemoryChannelTabsService {
    /// Stored tabs keyed by channel ID.
    tabs: Mutex<HashMap<Uuid, Vec<ChannelTab>>>,
}

#[async_graphql::async_trait::async_trait]
impl ChannelTabsApi for InMemoryChannelTabsService {
    async fn list_tabs(&self, channel_id: Uuid) -> Result<Vec<ChannelTab>, ChannelTabError> {
        let guard = self.tabs.lock().expect("tabs lock");
        Ok(guard.get(&channel_id).cloned().unwrap_or_default())
    }

    async fn create_tab(
        &self,
        viewer_id: Uuid,
        input: DomainCreateInput,
    ) -> Result<ChannelTab, ChannelTabError> {
        let validated = validate_create_input(&input)?;
        let mut guard = self.tabs.lock().expect("tabs lock");
        let list = guard.entry(validated.channel_id).or_default();
        let next_pos = i32::try_from(list.len()).unwrap_or(i32::MAX);
        let tab = ChannelTab {
            id: Uuid::now_v7(),
            channel_id: validated.channel_id,
            kind: validated.kind,
            title: validated.title,
            target_entity_id: validated.target_entity_id,
            target_url: validated.target_url,
            position: next_pos,
            created_by: viewer_id,
            created_at: Utc::now(),
        };
        list.push(tab.clone());
        Ok(tab)
    }

    async fn reorder_tabs(
        &self,
        channel_id: Uuid,
        ordered_ids: Vec<Uuid>,
    ) -> Result<Vec<ChannelTab>, ChannelTabError> {
        let mut guard = self.tabs.lock().expect("tabs lock");
        let list = guard.entry(channel_id).or_default();
        let reordered = domain_reorder_tabs(list, &ordered_ids);
        *list = reordered.clone();
        Ok(reordered)
    }

    async fn delete_tab(&self, channel_id: Uuid, tab_id: Uuid) -> Result<bool, ChannelTabError> {
        let mut guard = self.tabs.lock().expect("tabs lock");
        let Some(list) = guard.get_mut(&channel_id) else {
            return Ok(false);
        };
        if let Some(tab) = list.iter().find(|t| t.id == tab_id) {
            if tab.kind.is_builtin() {
                return Err(ChannelTabError::BuiltinTabCannotBeDeleted);
            }
        }
        let before = list.len();
        list.retain(|t| t.id != tab_id);
        Ok(list.len() < before)
    }
}

/// Resolve the request-scoped [`ChannelTabsApi`] from GraphQL context.
fn service(ctx: &Context<'_>) -> async_graphql::Result<Arc<dyn ChannelTabsApi>> {
    Ok(ctx.data::<Arc<dyn ChannelTabsApi>>()?.clone())
}

/// Query resolver helper returning all tabs for a channel.
pub async fn list_channel_tabs(
    ctx: &Context<'_>,
    channel_id: ID,
) -> async_graphql::Result<Vec<GraphqlChannelTab>> {
    let cid = parse_uuid(&channel_id, "channel")?;
    let tabs = service(ctx)?.list_tabs(cid).await.map_err(map_tab_error)?;
    Ok(tabs.into_iter().map(Into::into).collect())
}

/// Resolve the authenticated viewer ID from GraphQL context.
fn viewer_uuid(ctx: &Context<'_>) -> async_graphql::Result<Uuid> {
    let user_id = ctx
        .data_opt::<macro_user_id::user_id::MacroUserIdStr<'static>>()
        .ok_or_else(|| {
            async_graphql::Error::new("authentication required")
                .extend_with(|_, ext| ext.set("code", "UNAUTHENTICATED"))
        })?;
    let raw: &str = user_id.as_ref();
    Ok(Uuid::parse_str(raw).unwrap_or_else(|_| Uuid::new_v5(&Uuid::NAMESPACE_OID, raw.as_bytes())))
}

/// GraphQL mutation root exposing custom channel tab CRUD operations.
#[derive(Default)]
pub struct ChannelTabsMutationRoot;

#[Object]
impl ChannelTabsMutationRoot {
    /// Create a custom tab attached to a channel.
    async fn create_channel_tab(
        &self,
        ctx: &Context<'_>,
        input: CreateChannelTabInput,
    ) -> async_graphql::Result<GraphqlChannelTab> {
        let viewer_id = viewer_uuid(ctx)?;
        let channel_id = parse_uuid(&input.channel_id, "channel")?;
        let kind = ChannelTabKind::from_kind_str(&input.kind).map_err(map_tab_error)?;
        let target_entity_id = input
            .target_entity_id
            .as_ref()
            .map(|id| parse_uuid(id, "target entity"))
            .transpose()?;

        let tab = service(ctx)?
            .create_tab(
                viewer_id,
                DomainCreateInput {
                    channel_id,
                    kind,
                    title: input.title,
                    target_entity_id,
                    target_url: input.target_url,
                },
            )
            .await
            .map_err(map_tab_error)?;

        Ok(tab.into())
    }

    /// Reorder tabs for a channel while pinning `chat` at position `0`.
    async fn reorder_channel_tabs(
        &self,
        ctx: &Context<'_>,
        input: ReorderChannelTabsInput,
    ) -> async_graphql::Result<Vec<GraphqlChannelTab>> {
        let _viewer = viewer_uuid(ctx)?;
        let channel_id = parse_uuid(&input.channel_id, "channel")?;
        let ordered_ids = input
            .ordered_ids
            .iter()
            .map(|id| parse_uuid(id, "tab"))
            .collect::<async_graphql::Result<Vec<_>>>()?;

        let tabs = service(ctx)?
            .reorder_tabs(channel_id, ordered_ids)
            .await
            .map_err(map_tab_error)?;
        Ok(tabs.into_iter().map(Into::into).collect())
    }

    /// Delete a custom tab from a channel. Built-in tabs cannot be deleted.
    async fn delete_channel_tab(
        &self,
        ctx: &Context<'_>,
        channel_id: ID,
        tab_id: ID,
    ) -> async_graphql::Result<bool> {
        let _viewer = viewer_uuid(ctx)?;
        let cid = parse_uuid(&channel_id, "channel")?;
        let tid = parse_uuid(&tab_id, "tab")?;
        service(ctx)?
            .delete_tab(cid, tid)
            .await
            .map_err(map_tab_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_graphql::{EmptySubscription, Schema};
    use macro_user_id::user_id::MacroUserIdStr;

    struct QueryRoot;

    #[Object]
    impl QueryRoot {
        async fn channel_tabs(
            &self,
            ctx: &Context<'_>,
            channel_id: ID,
        ) -> async_graphql::Result<Vec<GraphqlChannelTab>> {
            list_channel_tabs(ctx, channel_id).await
        }
    }

    #[tokio::test]
    async fn graphql_channel_tabs_crud_and_validation() {
        let svc: Arc<dyn ChannelTabsApi> = Arc::new(InMemoryChannelTabsService::default());
        let schema = Schema::build(QueryRoot, ChannelTabsMutationRoot, EmptySubscription)
            .data(svc)
            .data(MacroUserIdStr::try_from_email("owner@example.com").unwrap())
            .finish();

        let channel_id = Uuid::now_v7();
        let entity_id = Uuid::now_v7();

        let bad_url = schema
            .execute(format!(
                r#"mutation {{ createChannelTab(input: {{ channelId: "{channel_id}", kind: "external_link", title: "Bad", targetUrl: "javascript:alert(1)" }}) {{ id }} }}"#
            ))
            .await;
        assert!(!bad_url.errors.is_empty());

        let created = schema
            .execute(format!(
                r#"mutation {{ createChannelTab(input: {{ channelId: "{channel_id}", kind: "document", title: "  Spec  ", targetEntityId: "{entity_id}" }}) {{ id title kind position }} }}"#
            ))
            .await;
        assert!(created.errors.is_empty(), "{:?}", created.errors);
        let data = created.data.into_json().expect("json");
        let tab_id = data["createChannelTab"]["id"].as_str().expect("id");
        assert_eq!(data["createChannelTab"]["title"], "Spec");

        let listed = schema
            .execute(format!(
                r#"query {{ channelTabs(channelId: "{channel_id}") {{ id title }} }}"#
            ))
            .await;
        assert!(listed.errors.is_empty());
        assert_eq!(
            listed.data.into_json().expect("json")["channelTabs"]
                .as_array()
                .expect("array")
                .len(),
            1
        );

        let deleted = schema
            .execute(format!(
                r#"mutation {{ deleteChannelTab(channelId: "{channel_id}", tabId: "{tab_id}") }}"#
            ))
            .await;
        assert!(deleted.errors.is_empty());
        assert_eq!(
            deleted.data.into_json().expect("json")["deleteChannelTab"],
            true
        );
    }
}

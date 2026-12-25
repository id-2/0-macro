//! GraphQL transport adapter and Postgres service for custom channel tabs.
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_graphql::{Context, ErrorExtensions, ID, InputObject, Object, SimpleObject};
use channels_core::channel_tabs::{
    ChannelTab, ChannelTabError, ChannelTabKind, ChannelTabRole,
    CreateChannelTabInput as DomainCreateInput, TabMutationAction, authorize_tab_mutation,
    reorder_tabs as domain_reorder_tabs, validate_create_input,
};
use chrono::Utc;
use entity_access_core::{
    models::{AccessError, EntityPermission, EntityType, ParticipantRole, ViewOnly},
    ports::EntityAccessService,
};
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::{PgPool, Row};
use uuid::Uuid;

#[cfg(test)]
mod test;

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

/// Resolves what a viewer may do with a channel's tabs.
///
/// `async_trait` keeps this object-safe: the schema stores it as `Arc<dyn _>`.
#[async_graphql::async_trait::async_trait]
pub trait ChannelTabsAccess: Send + Sync {
    /// The viewer's role in the channel, or an access error when they cannot see it.
    async fn channel_role(
        &self,
        viewer: &RoxUserIdStr<'static>,
        channel_id: Uuid,
    ) -> Result<ChannelTabRole, AccessError>;
}

/// [`ChannelTabsAccess`] backed by the shared entity access service.
pub struct EntityChannelTabsAccess<A>(Arc<A>);

impl<A> EntityChannelTabsAccess<A> {
    /// Wrap the shared entity access service.
    pub fn new(access: Arc<A>) -> Self {
        Self(access)
    }
}

#[async_graphql::async_trait::async_trait]
impl<A: EntityAccessService> ChannelTabsAccess for EntityChannelTabsAccess<A> {
    async fn channel_role(
        &self,
        viewer: &RoxUserIdStr<'static>,
        channel_id: Uuid,
    ) -> Result<ChannelTabRole, AccessError> {
        let receipt = self
            .0
            .generate_entity_access_receipt::<ViewOnly>(
                viewer,
                None,
                &channel_id.to_string(),
                EntityType::Channel,
            )
            .await?;
        tab_role(receipt.entity_permission())
    }
}

/// Translate a channel permission into the role the tab rules use.
fn tab_role(permission: &EntityPermission) -> Result<ChannelTabRole, AccessError> {
    match permission {
        EntityPermission::ChannelViewOnly => Ok(ChannelTabRole::Guest),
        EntityPermission::ChannelRole { role } => Ok(match role {
            ParticipantRole::Owner => ChannelTabRole::Owner,
            ParticipantRole::Admin => ChannelTabRole::Admin,
            ParticipantRole::Member => ChannelTabRole::Member,
        }),
        EntityPermission::AccessLevel { .. } | EntityPermission::TeamRole { .. } => {
            Err(AccessError::Unauthorized)
        }
    }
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
    let kind_raw: String = row.try_get("kind").map_err(storage_error)?;
    Ok(ChannelTab {
        id: row.try_get("id").map_err(storage_error)?,
        channel_id: row.try_get("channel_id").map_err(storage_error)?,
        kind: ChannelTabKind::from_kind_str(&kind_raw)?,
        title: row.try_get("title").map_err(storage_error)?,
        target_entity_id: row.try_get("target_entity_id").map_err(storage_error)?,
        target_url: row.try_get("target_url").map_err(storage_error)?,
        position: row.try_get("position").map_err(storage_error)?,
        created_by: row.try_get("created_by").map_err(storage_error)?,
        created_at: row.try_get("created_at").map_err(storage_error)?,
    })
}

/// Wrap a database failure so its text stays out of the response.
fn storage_error(error: sqlx::Error) -> ChannelTabError {
    ChannelTabError::Internal(rootcause::Report::new(error).into_dynamic())
}

/// Map an access failure to a structured GraphQL error.
fn map_access_error(err: AccessError) -> async_graphql::Error {
    let (code, message) = match &err {
        AccessError::Unauthorized | AccessError::UnauthorizedWithMessage(_) => {
            ("FORBIDDEN", "channel access denied")
        }
        AccessError::NotFound(_) => ("NOT_FOUND", "channel not found"),
        AccessError::BadRequest(_) => ("INVALID", "invalid channel"),
        AccessError::Unavailable(_) | AccessError::Internal(_) => {
            tracing::error!(error = ?err, "channel tabs access check failed");
            ("INTERNAL", "channel access check failed")
        }
    };
    async_graphql::Error::new(message).extend_with(|_, ext| ext.set("code", code))
}

/// Map a domain error to a structured GraphQL error.
fn map_tab_error(err: ChannelTabError) -> async_graphql::Error {
    let code = match &err {
        ChannelTabError::Forbidden => "FORBIDDEN",
        ChannelTabError::EmptyTitle
        | ChannelTabError::TitleTooLong { .. }
        | ChannelTabError::MissingTargetUrl
        | ChannelTabError::InvalidUrlScheme
        | ChannelTabError::MissingTargetEntity
        | ChannelTabError::BuiltinTabCannotBeDeleted
        | ChannelTabError::InvalidKind(_) => "INVALID",
        ChannelTabError::Internal(report) => {
            tracing::error!(error = ?report, "channel tabs storage failed");
            "INTERNAL"
        }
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
        .map_err(storage_error)?;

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
        .map_err(storage_error)?;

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
        .map_err(storage_error)?;

        Ok(tab)
    }

    async fn reorder_tabs(
        &self,
        channel_id: Uuid,
        ordered_ids: Vec<Uuid>,
    ) -> Result<Vec<ChannelTab>, ChannelTabError> {
        let existing = self.list_tabs(channel_id).await?;
        let reordered = domain_reorder_tabs(&existing, &ordered_ids);

        let mut tx = self.pool.begin().await.map_err(storage_error)?;

        for tab in &reordered {
            sqlx::query("UPDATE channel_tabs SET position = $1 WHERE id = $2 AND channel_id = $3")
                .bind(tab.position)
                .bind(tab.id)
                .bind(channel_id)
                .execute(&mut *tx)
                .await
                .map_err(storage_error)?;
        }

        tx.commit().await.map_err(storage_error)?;

        Ok(reordered)
    }

    async fn delete_tab(&self, channel_id: Uuid, tab_id: Uuid) -> Result<bool, ChannelTabError> {
        let row = sqlx::query("SELECT kind FROM channel_tabs WHERE id = $1 AND channel_id = $2")
            .bind(tab_id)
            .bind(channel_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(storage_error)?;

        let Some(row) = row else {
            return Ok(false);
        };
        let kind_raw: String = row.try_get("kind").map_err(storage_error)?;
        if ChannelTabKind::from_kind_str(&kind_raw)?.is_builtin() {
            return Err(ChannelTabError::BuiltinTabCannotBeDeleted);
        }

        let res = sqlx::query("DELETE FROM channel_tabs WHERE id = $1 AND channel_id = $2")
            .bind(tab_id)
            .bind(channel_id)
            .execute(&self.pool)
            .await
            .map_err(storage_error)?;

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
    let viewer = require_viewer(ctx)?;
    let cid = parse_uuid(&channel_id, "channel")?;
    channel_role(ctx, &viewer, cid).await?;
    let tabs = service(ctx)?.list_tabs(cid).await.map_err(map_tab_error)?;
    Ok(tabs.into_iter().map(Into::into).collect())
}

/// Resolve the authenticated viewer from GraphQL context.
fn require_viewer(ctx: &Context<'_>) -> async_graphql::Result<RoxUserIdStr<'static>> {
    ctx.data_opt::<RoxUserIdStr<'static>>()
        .cloned()
        .ok_or_else(|| {
            async_graphql::Error::new("authentication required")
                .extend_with(|_, ext| ext.set("code", "UNAUTHENTICATED"))
        })
}

/// Resolve the viewer's role in a channel, refusing viewers who cannot see it.
async fn channel_role(
    ctx: &Context<'_>,
    viewer: &RoxUserIdStr<'static>,
    channel_id: Uuid,
) -> async_graphql::Result<ChannelTabRole> {
    ctx.data::<Arc<dyn ChannelTabsAccess>>()?
        .channel_role(viewer, channel_id)
        .await
        .map_err(map_access_error)
}

/// The stable creator ID stored in `channel_tabs.created_by`.
fn creator_uuid(viewer: &RoxUserIdStr<'static>) -> Uuid {
    let raw: &str = viewer.as_ref();
    Uuid::parse_str(raw).unwrap_or_else(|_| Uuid::new_v5(&Uuid::NAMESPACE_OID, raw.as_bytes()))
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
        let viewer = require_viewer(ctx)?;
        let channel_id = parse_uuid(&input.channel_id, "channel")?;
        let role = channel_role(ctx, &viewer, channel_id).await?;
        authorize_tab_mutation(true, role, TabMutationAction::Create).map_err(map_tab_error)?;
        let kind = ChannelTabKind::from_kind_str(&input.kind).map_err(map_tab_error)?;
        let target_entity_id = input
            .target_entity_id
            .as_ref()
            .map(|id| parse_uuid(id, "target entity"))
            .transpose()?;

        let tab = service(ctx)?
            .create_tab(
                creator_uuid(&viewer),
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
        let viewer = require_viewer(ctx)?;
        let channel_id = parse_uuid(&input.channel_id, "channel")?;
        let role = channel_role(ctx, &viewer, channel_id).await?;
        authorize_tab_mutation(true, role, TabMutationAction::Reorder).map_err(map_tab_error)?;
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
    ///
    /// Only the tab's creator and the channel's owner and admins may delete it.
    async fn delete_channel_tab(
        &self,
        ctx: &Context<'_>,
        channel_id: ID,
        tab_id: ID,
    ) -> async_graphql::Result<bool> {
        let viewer = require_viewer(ctx)?;
        let cid = parse_uuid(&channel_id, "channel")?;
        let tid = parse_uuid(&tab_id, "tab")?;
        let role = channel_role(ctx, &viewer, cid).await?;
        let service = service(ctx)?;
        let tabs = service.list_tabs(cid).await.map_err(map_tab_error)?;
        let Some(tab) = tabs.iter().find(|tab| tab.id == tid) else {
            return Ok(false);
        };
        let is_creator = tab.created_by == creator_uuid(&viewer);
        authorize_tab_mutation(true, role, TabMutationAction::Delete { is_creator })
            .map_err(map_tab_error)?;
        service.delete_tab(cid, tid).await.map_err(map_tab_error)
    }
}

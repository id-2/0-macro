//! Ports (trait contracts) for the workspace layouts domain.

use rox_user_id::user_id::RoxUserIdStr;
use uuid::Uuid;

use crate::models::{WorkspaceLayout, WorkspaceLayoutError, WorkspaceLayoutPatch};

/// What storing a layout did.
#[derive(Debug, PartialEq)]
pub enum StoreOutcome {
    /// The layout as it is stored now.
    Stored(WorkspaceLayout),
    /// Another of the person's layouts has the name.
    NameTaken,
    /// A create past the limit, or a change to a layout that does not exist.
    Refused,
}

/// Outbound persistence port for workspace layouts.
pub trait WorkspaceLayoutsRepo: Send + Sync + 'static {
    /// The error type returned by repository operations.
    type Err: std::error::Error + Send + Sync + 'static;

    /// The person's layouts, oldest first.
    fn list(
        &self,
        user_id: &RoxUserIdStr<'_>,
    ) -> impl Future<Output = Result<Vec<WorkspaceLayout>, Self::Err>> + Send;

    /// Store a new layout, or replace the person's layout with the same id.
    /// Refused when they already have `limit` others.
    fn create(
        &self,
        user_id: &RoxUserIdStr<'_>,
        layout: &WorkspaceLayout,
        limit: i64,
    ) -> impl Future<Output = Result<StoreOutcome, Self::Err>> + Send;

    /// Change the given parts. Refused when the person has no such layout.
    fn update(
        &self,
        user_id: &RoxUserIdStr<'_>,
        id: Uuid,
        patch: &WorkspaceLayoutPatch,
    ) -> impl Future<Output = Result<StoreOutcome, Self::Err>> + Send;

    /// Delete the person's layout, if it is there.
    fn delete(
        &self,
        user_id: &RoxUserIdStr<'_>,
        id: Uuid,
    ) -> impl Future<Output = Result<(), Self::Err>> + Send;
}

/// Inbound service port: the workspace layouts API used by drivers (HTTP).
/// Every operation touches only the given person's layouts.
pub trait WorkspaceLayoutsService: Send + Sync + 'static {
    /// The person's layouts, oldest first.
    fn list(
        &self,
        user_id: &RoxUserIdStr<'_>,
    ) -> impl Future<Output = Result<Vec<WorkspaceLayout>, WorkspaceLayoutError>> + Send;

    /// Save a layout under a new name. Retrying with the same id is safe.
    fn create(
        &self,
        user_id: &RoxUserIdStr<'_>,
        layout: WorkspaceLayout,
    ) -> impl Future<Output = Result<WorkspaceLayout, WorkspaceLayoutError>> + Send;

    /// Rename a layout, replace its tabs, or both.
    fn update(
        &self,
        user_id: &RoxUserIdStr<'_>,
        id: Uuid,
        patch: WorkspaceLayoutPatch,
    ) -> impl Future<Output = Result<WorkspaceLayout, WorkspaceLayoutError>> + Send;

    /// Delete a layout. Deleting one that is gone succeeds.
    fn delete(
        &self,
        user_id: &RoxUserIdStr<'_>,
        id: Uuid,
    ) -> impl Future<Output = Result<(), WorkspaceLayoutError>> + Send;
}

//! Workspace layouts service implementation.

#[cfg(test)]
mod test;

use rox_user_id::user_id::RoxUserIdStr;
use uuid::Uuid;

use crate::models::{
    MAX_LAYOUTS_PER_USER, WorkspaceLayout, WorkspaceLayoutError, WorkspaceLayoutPatch,
    validate_state, validated_name,
};
use crate::ports::{StoreOutcome, WorkspaceLayoutsRepo, WorkspaceLayoutsService};

/// Concrete workspace layouts service backed by a [WorkspaceLayoutsRepo].
#[derive(Debug, Clone)]
pub struct WorkspaceLayoutsServiceImpl<R> {
    repo: R,
}

impl<R: WorkspaceLayoutsRepo> WorkspaceLayoutsServiceImpl<R> {
    /// Create a workspace layouts service backed by the provided repository.
    pub fn new(repo: R) -> Self {
        Self { repo }
    }
}

fn internal(error: impl std::error::Error + Send + Sync + 'static) -> WorkspaceLayoutError {
    WorkspaceLayoutError::Internal(rootcause::Report::new(error).into_dynamic())
}

impl<R: WorkspaceLayoutsRepo> WorkspaceLayoutsService for WorkspaceLayoutsServiceImpl<R> {
    #[tracing::instrument(err, skip_all)]
    async fn list(
        &self,
        user_id: &RoxUserIdStr<'_>,
    ) -> Result<Vec<WorkspaceLayout>, WorkspaceLayoutError> {
        self.repo.list(user_id).await.map_err(internal)
    }

    #[tracing::instrument(skip_all, fields(layout_id = %layout.id, tabs = layout.state.tabs.len()))]
    async fn create(
        &self,
        user_id: &RoxUserIdStr<'_>,
        layout: WorkspaceLayout,
    ) -> Result<WorkspaceLayout, WorkspaceLayoutError> {
        validate_state(&layout.state)?;
        let layout = WorkspaceLayout {
            name: validated_name(&layout.name)?,
            ..layout
        };

        let outcome = self
            .repo
            .create(user_id, &layout, MAX_LAYOUTS_PER_USER)
            .await
            .map_err(internal)?;

        match outcome {
            StoreOutcome::Stored(stored) => Ok(stored),
            StoreOutcome::NameTaken => Err(WorkspaceLayoutError::NameTaken),
            StoreOutcome::Refused => Err(WorkspaceLayoutError::LimitReached),
        }
    }

    #[tracing::instrument(skip_all, fields(layout_id = %id))]
    async fn update(
        &self,
        user_id: &RoxUserIdStr<'_>,
        id: Uuid,
        patch: WorkspaceLayoutPatch,
    ) -> Result<WorkspaceLayout, WorkspaceLayoutError> {
        if let Some(state) = &patch.state {
            validate_state(state)?;
        }
        let patch = WorkspaceLayoutPatch {
            name: patch.name.as_deref().map(validated_name).transpose()?,
            state: patch.state,
        };

        let outcome = self
            .repo
            .update(user_id, id, &patch)
            .await
            .map_err(internal)?;

        match outcome {
            StoreOutcome::Stored(stored) => Ok(stored),
            StoreOutcome::NameTaken => Err(WorkspaceLayoutError::NameTaken),
            StoreOutcome::Refused => Err(WorkspaceLayoutError::NotFound),
        }
    }

    #[tracing::instrument(err, skip_all, fields(layout_id = %id))]
    async fn delete(
        &self,
        user_id: &RoxUserIdStr<'_>,
        id: Uuid,
    ) -> Result<(), WorkspaceLayoutError> {
        self.repo.delete(user_id, id).await.map_err(internal)
    }
}

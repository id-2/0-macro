//! Home layouts service implementation.

#[cfg(test)]
mod test;

use entity_access_core::models::{
    AdminTeamRole, EntityAccessReceipt, MemberTeamRole, RequiredPermission,
};
use rox_user_id::user_id::RoxUserIdStr;
use uuid::Uuid;

use crate::models::{ApplicableHomeLayouts, HomeLayout, HomeLayoutError};
use crate::ports::{
    HomeLayoutOwner, HomeLayoutsRepo, HomeLayoutsService, HomeWidgetsRepo, HomeWidgetsService,
    StoredHomeLayouts,
};
use crate::widgets::{HomeSurfaceReport, HomeWidgetSettings, HomeWidgetSettingsPatch, HomeWidgets};

/// Concrete Home layouts service backed by a [HomeLayoutsRepo].
#[derive(Debug, Clone)]
pub struct HomeLayoutsServiceImpl<R> {
    repo: R,
}

fn internal(error: impl std::error::Error + Send + Sync + 'static) -> HomeLayoutError {
    HomeLayoutError::Internal(rootcause::Report::new(error).into_dynamic())
}

fn team_id<P: RequiredPermission>(
    receipt: &EntityAccessReceipt<P>,
) -> Result<Uuid, HomeLayoutError> {
    Uuid::parse_str(&receipt.entity().entity_id).map_err(internal)
}

impl<R: HomeLayoutsRepo> HomeLayoutsServiceImpl<R> {
    /// Create a Home layouts service backed by the provided repository.
    pub fn new(repo: R) -> Self {
        Self { repo }
    }

    async fn save(
        &self,
        owner: HomeLayoutOwner,
        layout: HomeLayout,
    ) -> Result<HomeLayout, HomeLayoutError> {
        layout.validate()?;
        self.repo.replace(&owner, &layout).await.map_err(internal)?;

        Ok(layout)
    }
}

impl<R: HomeLayoutsRepo> HomeLayoutsService for HomeLayoutsServiceImpl<R> {
    #[tracing::instrument(err, skip_all)]
    async fn applicable(
        &self,
        user_id: &RoxUserIdStr<'_>,
        team: Option<EntityAccessReceipt<MemberTeamRole>>,
    ) -> Result<ApplicableHomeLayouts, HomeLayoutError> {
        let team_id = team.as_ref().map(team_id).transpose()?;
        let StoredHomeLayouts {
            personal,
            team: team_layout,
            global,
        } = self
            .repo
            .applicable(user_id, team_id)
            .await
            .map_err(internal)?;

        Ok(ApplicableHomeLayouts {
            personal,
            team: team_layout,
            global,
            team_id,
            can_edit_team: team
                .is_some_and(|receipt| receipt.entity_permission().satisfies::<AdminTeamRole>()),
        })
    }

    #[tracing::instrument(skip_all, fields(widgets = layout.widgets.len()))]
    async fn save_personal(
        &self,
        user_id: RoxUserIdStr<'static>,
        layout: HomeLayout,
    ) -> Result<HomeLayout, HomeLayoutError> {
        self.save(HomeLayoutOwner::User(user_id), layout).await
    }

    #[tracing::instrument(err, skip_all)]
    async fn reset_personal(&self, user_id: RoxUserIdStr<'static>) -> Result<(), HomeLayoutError> {
        self.repo
            .delete(&HomeLayoutOwner::User(user_id))
            .await
            .map_err(internal)
    }

    #[tracing::instrument(skip_all, fields(
        team_id = %team.entity().entity_id,
        widgets = layout.widgets.len(),
    ))]
    async fn save_team(
        &self,
        team: EntityAccessReceipt<AdminTeamRole>,
        layout: HomeLayout,
    ) -> Result<HomeLayout, HomeLayoutError> {
        self.save(HomeLayoutOwner::Team(team_id(&team)?), layout)
            .await
    }

    #[tracing::instrument(err, skip_all, fields(team_id = %team.entity().entity_id))]
    async fn reset_team(
        &self,
        team: EntityAccessReceipt<AdminTeamRole>,
    ) -> Result<(), HomeLayoutError> {
        self.repo
            .delete(&HomeLayoutOwner::Team(team_id(&team)?))
            .await
            .map_err(internal)
    }
}

/// Concrete widget settings service backed by a [HomeWidgetsRepo].
#[derive(Debug, Clone)]
pub struct HomeWidgetsServiceImpl<R> {
    repo: R,
}

impl<R: HomeWidgetsRepo> HomeWidgetsServiceImpl<R> {
    /// Create a widget settings service backed by the provided repository.
    pub fn new(repo: R) -> Self {
        Self { repo }
    }
}

impl<R: HomeWidgetsRepo> HomeWidgetsService for HomeWidgetsServiceImpl<R> {
    #[tracing::instrument(name = "home_widgets.read", err, skip_all)]
    async fn read(&self, user_id: &RoxUserIdStr<'_>) -> Result<HomeWidgets, HomeLayoutError> {
        self.repo.read(user_id).await.map_err(internal)
    }

    #[tracing::instrument(name = "home_widgets.change", skip_all, fields(
        mail = patch.mail.is_some(),
        sessions = patch.sessions.is_some(),
        tracking = patch.tracking.is_some(),
    ))]
    async fn change(
        &self,
        user_id: &RoxUserIdStr<'_>,
        patch: HomeWidgetSettingsPatch,
    ) -> Result<HomeWidgetSettings, HomeLayoutError> {
        patch.validate()?;
        self.repo.change(user_id, &patch).await.map_err(internal)
    }

    #[tracing::instrument(name = "home_widgets.record", skip_all, fields(
        surface = report.surface.as_ref(),
        widgets = report.widgets.len(),
        actions = report.actions.len(),
    ))]
    async fn record(
        &self,
        user_id: &RoxUserIdStr<'_>,
        mut report: HomeSurfaceReport,
    ) -> Result<(), HomeLayoutError> {
        report.validate()?;
        report.keep_known_actions();
        self.repo.record(user_id, &report).await.map_err(internal)
    }
}

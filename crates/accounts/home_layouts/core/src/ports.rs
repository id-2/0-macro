//! Ports (trait contracts) for the Home layouts domain.

use entity_access_core::models::{AdminTeamRole, EntityAccessReceipt, MemberTeamRole};
use rox_user_id::user_id::RoxUserIdStr;
use uuid::Uuid;

use crate::models::{ApplicableHomeLayouts, HomeLayout, HomeLayoutError};
use crate::widgets::{HomeSurfaceReport, HomeWidgetSettings, HomeWidgetSettingsPatch, HomeWidgets};

/// Whose layout a write changes.
#[derive(Debug, Clone, PartialEq)]
pub enum HomeLayoutOwner {
    /// One person's own layout.
    User(RoxUserIdStr<'static>),
    /// A team's default.
    Team(Uuid),
}

/// The stored layouts that can apply to a person.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StoredHomeLayouts {
    /// The person's own.
    pub personal: Option<HomeLayout>,
    /// The team's.
    pub team: Option<HomeLayout>,
    /// The installation's.
    pub global: Option<HomeLayout>,
}

/// Outbound persistence port for Home layouts.
pub trait HomeLayoutsRepo: Send + Sync + 'static {
    /// The error type returned by repository operations.
    type Err: std::error::Error + Send + Sync + 'static;

    /// The person's layout, `team_id`'s default and the installation's.
    fn applicable(
        &self,
        user_id: &RoxUserIdStr<'_>,
        team_id: Option<Uuid>,
    ) -> impl Future<Output = Result<StoredHomeLayouts, Self::Err>> + Send;

    /// Store the owner's layout, replacing the one they had.
    fn replace(
        &self,
        owner: &HomeLayoutOwner,
        layout: &HomeLayout,
    ) -> impl Future<Output = Result<(), Self::Err>> + Send;

    /// Delete the owner's layout, if there is one.
    fn delete(&self, owner: &HomeLayoutOwner)
    -> impl Future<Output = Result<(), Self::Err>> + Send;
}

/// Inbound service port: the Home layouts API used by drivers (HTTP). Team
/// operations take the receipt that proves the caller's role in the team.
pub trait HomeLayoutsService: Send + Sync + 'static {
    /// Every layout that can apply to the person, who is on the team of
    /// `team` when it is present.
    fn applicable(
        &self,
        user_id: &RoxUserIdStr<'_>,
        team: Option<EntityAccessReceipt<MemberTeamRole>>,
    ) -> impl Future<Output = Result<ApplicableHomeLayouts, HomeLayoutError>> + Send;

    /// Save the person's own layout.
    fn save_personal(
        &self,
        user_id: RoxUserIdStr<'static>,
        layout: HomeLayout,
    ) -> impl Future<Output = Result<HomeLayout, HomeLayoutError>> + Send;

    /// Drop the person's own layout, so the default applies again.
    fn reset_personal(
        &self,
        user_id: RoxUserIdStr<'static>,
    ) -> impl Future<Output = Result<(), HomeLayoutError>> + Send;

    /// Set the team's default.
    fn save_team(
        &self,
        team: EntityAccessReceipt<AdminTeamRole>,
        layout: HomeLayout,
    ) -> impl Future<Output = Result<HomeLayout, HomeLayoutError>> + Send;

    /// Drop the team's default.
    fn reset_team(
        &self,
        team: EntityAccessReceipt<AdminTeamRole>,
    ) -> impl Future<Output = Result<(), HomeLayoutError>> + Send;
}

/// Outbound persistence port for widget settings and what is remembered
/// about their use.
pub trait HomeWidgetsRepo: Send + Sync + 'static {
    /// The error type returned by repository operations.
    type Err: std::error::Error + Send + Sync + 'static;

    /// The person's settings, surfaces and recent actions.
    fn read(
        &self,
        user_id: &RoxUserIdStr<'_>,
    ) -> impl Future<Output = Result<HomeWidgets, Self::Err>> + Send;

    /// Merge the change into the person's settings. What a tracking choice it
    /// turns off had collected is deleted with it.
    fn change(
        &self,
        user_id: &RoxUserIdStr<'_>,
        patch: &HomeWidgetSettingsPatch,
    ) -> impl Future<Output = Result<HomeWidgetSettings, Self::Err>> + Send;

    /// Store a surface's report, without the parts the person does not let be
    /// remembered.
    fn record(
        &self,
        user_id: &RoxUserIdStr<'_>,
        report: &HomeSurfaceReport,
    ) -> impl Future<Output = Result<(), Self::Err>> + Send;
}

/// Inbound service port: a person's own widget settings and their use.
pub trait HomeWidgetsService: Send + Sync + 'static {
    /// The person's settings, surfaces and recent actions.
    fn read(
        &self,
        user_id: &RoxUserIdStr<'_>,
    ) -> impl Future<Output = Result<HomeWidgets, HomeLayoutError>> + Send;

    /// Change the person's settings.
    fn change(
        &self,
        user_id: &RoxUserIdStr<'_>,
        patch: HomeWidgetSettingsPatch,
    ) -> impl Future<Output = Result<HomeWidgetSettings, HomeLayoutError>> + Send;

    /// Take what one of the person's surfaces saw.
    fn record(
        &self,
        user_id: &RoxUserIdStr<'_>,
        report: HomeSurfaceReport,
    ) -> impl Future<Output = Result<(), HomeLayoutError>> + Send;
}

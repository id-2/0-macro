use utoipa::OpenApi;

#[expect(
    unused_imports,
    reason = "utoipa path macros require these generated symbols in scope"
)]
use crate::axum_router::{
    __path_check_action, __path_confirm_sponsorship, __path_create_action, __path_delete_action,
    __path_detach_action, __path_execute_action, __path_execute_routine_plan, __path_get_action,
    __path_get_dry_run, __path_get_routine_plan, __path_get_sponsorship, __path_health,
    __path_list_actions, __path_list_history, __path_revoke_sponsorship, __path_set_action_enabled,
    __path_set_action_preferences, __path_set_appearance, __path_spawn_sub_routine,
    __path_start_dry_run, __path_update_action, RoutineAppsCode, RoutineAppsErrorBody,
    RoutineLimitCode, RoutineLimitErrorBody, ScheduledActionResponse, SetScheduledActionEnabled,
    SponsorshipErrorBody,
};
#[expect(
    unused_imports,
    reason = "utoipa path macros require these generated symbols in scope"
)]
use crate::bot_limit_router::{__path_bot_limit, __path_run_costs, __path_set_bot_caps};
#[expect(
    unused_imports,
    reason = "utoipa path macros require these generated symbols in scope"
)]
use crate::draft_job_router::{
    __path_discard_draft_job, __path_get_draft_job, __path_list_draft_jobs, __path_start_draft_job,
};
#[expect(
    unused_imports,
    reason = "utoipa path macros require these generated symbols in scope"
)]
use crate::draft_router::__path_draft_routine;
#[expect(
    unused_imports,
    reason = "utoipa path macros require these generated symbols in scope"
)]
use crate::initiative_router::{__path_get_initiative, __path_set_initiative};
#[expect(
    unused_imports,
    reason = "utoipa path macros require these generated symbols in scope"
)]
use crate::task_plan_router::__path_preview_task_plan;
#[expect(
    unused_imports,
    reason = "utoipa path macros require these generated symbols in scope"
)]
use crate::template_router::{
    __path_activate_template, __path_get_template, __path_share_template, __path_unshare_template,
};
#[expect(
    unused_imports,
    reason = "utoipa path macros require these generated symbols in scope"
)]
use crate::usage_router::{__path_routine_usage, __path_routines_usage, __path_run_usage};

use entity_kind::{AppearanceColor, AppearanceIcon, EntityAppearance};
use scheduled_action_core::event_trigger::{
    ActionTrigger, EventFilter, EventFilters, EventName, GithubSelectorInput,
    PayloadConditionInput, PayloadScalar, PropertySelector,
};
use scheduled_action_core::models::{
    ActionConfiguration, ActionConfigurationUpdate, ActionExecutionRecord, ActionKind,
    ExecutionResource, ExecutionResourceType, ExecutionResult, InProgressExecution, Schedule,
    ScheduledAction, ScheduledActionUpdate,
};
use shared_types::response::EmptyResponse;
use {ai_billing_core::PlanTier, ai_billing_inbound::admission::AiAdmissionErrorBody};

#[derive(OpenApi)]
#[openapi(
    info(
        title = "scheduled_action",
        description = "API for managing scheduled actions",
        terms_of_service = "https://rox.one/terms",
    ),
    paths(
        crate::axum_router::health,
        crate::axum_router::list_actions,
        crate::axum_router::get_action,
        crate::axum_router::create_action,
        crate::axum_router::check_action,
        crate::axum_router::spawn_sub_routine,
        crate::axum_router::update_action,
        crate::axum_router::flow::get_flow,
        crate::axum_router::flow::set_flow_layout,
        crate::axum_router::flow::reorder_flow,
        crate::axum_router::set_action_enabled,
        crate::axum_router::set_action_preferences,
        crate::axum_router::set_appearance,
        crate::axum_router::delete_action,
        crate::axum_router::detach_action,
        crate::axum_router::execute_action,
        crate::axum_router::get_routine_plan,
        crate::axum_router::execute_routine_plan,
        crate::axum_router::trials::start_trial,
        crate::axum_router::trials::get_trial,
        crate::axum_router::trials::stop_trial,
        crate::axum_router::start_dry_run,
        crate::axum_router::get_dry_run,
        crate::axum_router::stop_run,
        crate::axum_router::list_history,
        crate::axum_router::list_code_upgrades,
        crate::axum_router::list_unusable_items,
        crate::axum_router::get_sponsorship,
        crate::axum_router::confirm_sponsorship,
        crate::axum_router::revoke_sponsorship,
        crate::axum_router::catalog,
        crate::bot_limit_router::bot_limit,
        crate::bot_limit_router::set_bot_caps,
        crate::bot_limit_router::run_costs,
        crate::initiative_router::get_initiative,
        crate::initiative_router::set_initiative,
        crate::draft_router::draft_routine,
        crate::draft_job_router::start_draft_job,
        crate::draft_job_router::list_draft_jobs,
        crate::draft_job_router::get_draft_job,
        crate::draft_job_router::discard_draft_job,
        crate::suggestion_router::list_suggestions,
        crate::suggestion_router::review_suggestions,
        crate::suggestion_router::retire_suggestion,
        crate::suggestion_router::dismiss_suggestion,
        crate::suggestion_router::suggest_routine,
        crate::task_plan_router::preview_task_plan,
        crate::template_router::share_template,
        crate::template_router::get_template,
        crate::template_router::unshare_template,
        crate::template_router::activate_template,
        crate::usage_router::run_usage,
        crate::usage_router::routine_usage,
        crate::usage_router::routines_usage,
    ),
    components(
        schemas(
            AiAdmissionErrorBody,
            scheduled_action_core::flow::FlowBinding,
            scheduled_action_core::flow::FlowLayoutUpdate,
            scheduled_action_core::flow::FlowPosition,
            scheduled_action_core::flow::FlowStepKind,
            scheduled_action_core::flow::FlowOrder,
            scheduled_action_core::flow::FlowConflict,
            PlanTier,
            RoutineLimitCode,
            RoutineLimitErrorBody,
            SponsorshipErrorBody,
            scheduled_action_core::sponsorship::SponsorshipView,
            scheduled_action_core::sponsorship::SponsorshipStatus,
            scheduled_action_core::sponsorship::SponsorshipPauseReason,
            scheduled_action_core::sponsorship::SponsorshipActionSummary,
            scheduled_action_core::sponsorship::SponsorshipTriggerSummary,
            scheduled_action_core::sponsorship::SponsorshipTerm,
            scheduled_action_core::sponsorship::ConfirmSponsorshipRequest,
            scheduled_action_core::sponsorship::RevokeSponsorshipRequest,
            crate::bot_limit_router::BotLimit,
            crate::bot_limit_router::BotLimitBot,
            ai_admission::bot_limit::BotCapsChange,
            ai_admission::bot_limit::LimitLevel,
            ai_admission::bot_limit::LimitSource,
            ai_admission::bot_limit::RunCosts,
            scheduled_action_core::initiative::Initiative,
            crate::initiative_router::SetInitiative,
            RoutineAppsCode,
            RoutineAppsErrorBody,
            crate::axum_router::ExecutionRecordResponse,
            scheduled_action_core::models::SubRoutine,
            scheduled_action_core::block_reasons::BotRoutine,
            scheduled_action_core::block_reasons::BlockReason,
            scheduled_action_core::block_reasons::RoutinePriority,
            scheduled_action_core::block_reasons::RoutinePreferences,
            scheduled_action_core::models::CreatedRoutine,
            scheduled_action_core::catalog::CatalogEntry,
            routine_program::Surface,
            routine_program::NamedItemKind,
            scheduled_action_core::suggestions::model::RoutineSuggestions,
            scheduled_action_core::suggestions::model::RoutineSuggestion,
            scheduled_action_core::suggestions::model::SuggestedPick,
            scheduled_action_core::suggestions::model::SuggestionFrom,
            scheduled_action_core::suggestions::model::GenerationStatus,
            scheduled_action_core::suggestions::model::SuggestRequest,
            scheduled_action_core::suggestions::model::SuggestOutcome,
            scheduled_action_core::suggestions::model::SuggestionReview,
            scheduled_action_core::suggestions::model::ReviewedSuggestion,
            scheduled_action_core::suggestions::state::RoutineSuggestionState,
            scheduled_action_core::suggestions::model::RetireSuggestion,
            crate::draft_router::DraftRoutineRequest,
            scheduled_action_core::drafts::DraftRequest,
            scheduled_action_core::drafts::RoutineSoFar,
            scheduled_action_core::drafts::StepKind,
            scheduled_action_core::drafts::DraftContext,
            scheduled_action_core::drafts::Draft,
            scheduled_action_core::drafts::DraftedRoutine,
            scheduled_action_core::drafts::DraftedStep,
            scheduled_action_core::drafts::StepProblem,
            scheduled_action_core::drafts::DraftCreated,
            crate::draft_job_router::StartDraftJobRequest,
            scheduled_action_core::drafts::jobs::DraftJob,
            scheduled_action_core::drafts::jobs::DraftJobState,
            scheduled_action_core::drafts::jobs::DraftAsked,
            scheduled_action_core::drafts::jobs::DraftKind,
            scheduled_action_core::drafts::jobs::DraftUpdate,
            scheduled_action_core::drafts::jobs::DraftUpdateState,
            scheduled_action_core::drafts::progress::DraftJobProgress,
            scheduled_action_core::drafts::progress::DraftStage,
            scheduled_action_core::drafts::progress::CheckSummary,
            scheduled_action_core::drafts::progress::StepTitle,
            scheduled_action_core::task_plan::PreviewTaskPlanRequest,
            scheduled_action_core::task_plan::PlanPreview,
            scheduled_action_core::task_plan::BlockedReason,
            scheduled_action_core::task_plan::TaskPlan,
            scheduled_action_core::task_plan::PlanStep,
            scheduled_action_core::code_upgrade::CodeUpgrade,
            scheduled_action_core::knob_entities::UnusableKnob,
            scheduled_action_core::code_upgrade::UpgradeOutcome,
            ScheduledAction,
            EntityAppearance, AppearanceIcon, AppearanceColor,
            ScheduledActionResponse,
            ActionConfiguration,
            ActionConfigurationUpdate,
            scheduled_action_core::models::RoutineCheck,
            scheduled_action_core::models::CheckedStepProblems,
            scheduled_action_core::models::CreatedItem,
            crate::axum_router::CheckRoutineRequest,
            ActionTrigger,
            scheduled_action_core::event_trigger::RoutineTrigger,
            scheduled_action_core::event_trigger::RoutineTriggers,
            EventFilter,
            EventFilters,
            EventName,
            GithubSelectorInput,
            PayloadConditionInput,
            PayloadScalar,
            PropertySelector,
            SetScheduledActionEnabled,
            Schedule,
            ActionKind,
            ExecutionResource,
            ExecutionResourceType,
            ExecutionResult,
            InProgressExecution,
            ActionExecutionRecord,
            scheduled_action_core::confirmed_plan::RoutinePlan,
            scheduled_action_core::confirmed_plan::PlanVersion,
            scheduled_action_core::confirmed_plan::PlannedCode,
            scheduled_action_core::confirmed_plan::PlannedAgent,
            scheduled_action_core::confirmed_plan::ConfirmRoutinePlan,
            crate::axum_router::trials::StopTrial,
            scheduled_action_core::dry_run::TrialDraft,
            scheduled_action_core::dry_run::TrialMode,
            scheduled_action_core::dry_run::TrialRequest,
            scheduled_action_core::dry_run::TrialReceipt,
            scheduled_action_core::dry_run::TrialView,
            scheduled_action_core::dry_run::DryRunView,
            scheduled_action_core::dry_run::DraftDetails,
            scheduled_action_core::dry_run::DraftedAction,
            ScheduledActionUpdate,
            EmptyResponse,
            scheduled_action_core::templates::RoutineTemplate,
            scheduled_action_core::templates::ShareRoutineTemplate,
            scheduled_action_core::templates::TemplateVariable,
            scheduled_action_core::templates::VariableFill,
            crate::usage_router::RunUsageRequest,
            crate::usage_router::RoutinesUsageRequest,
            scheduled_action_core::usage::UsageSource,
            scheduled_action_core::usage::UsageTotals,
            scheduled_action_core::usage::RunUsage,
            scheduled_action_core::usage::RunUsagePart,
            scheduled_action_core::usage::RoutineUsageSummary,
            scheduled_action_core::usage::RoutineUsageTotal,
            scheduled_action_core::usage::ListedRoutineUsage,
            scheduled_action_core::usage::StepUsage,
            scheduled_action_core::usage::ModelUsage,
            scheduled_action_core::usage::DayUsage,
            scheduled_action_core::usage::RunTotal,
            scheduled_action_core::usage::RoutinesUsage,
            routine_program::AgentTask,
            routine_program::AgentSelection,
            routine_program::RoutineModelId,
            routine_program::CodeIdentity,
            routine_program::RoutineTask,
            routine_program::RoutineProgram,
            routine_program::Step,
            routine_program::CodeStep,
            routine_program::AgentStep,
            routine_program::Knob,
            routine_program::SubRoutineDefinition,
            routine_program::SubRoutineTrigger,
            routine_program::RoutineInput,
            routine_program::InputKind,
            scheduled_action_core::models::SpawnSubRoutine,
        ),
    ),
    tags(
        (name = "scheduled actions", description = "Scheduled action service")
    )
)]
pub struct ApiDoc;

#[cfg(test)]
mod test;

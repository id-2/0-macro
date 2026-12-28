//! Authenticated PostgreSQL-backed REST handlers for the Rox account cabinet (`/account/*`).
//!
//! Mounted under both `/` and `/auth` by `api.rs`. Covers:
//! - Overview & provisioning retry (`GET /account/overview`, `POST /account/provisioning/retry`)
//! - Live inference quotas (`GET /account/quotas`)
//! - Profile & privacy (`GET /account/profile`, `PATCH /account/profile`)
//! - Security, passkeys & sessions (`GET /account/security`, `POST /account/passkeys`,
//!   `PATCH/DELETE /account/passkeys/{id}`, `DELETE /account/sessions/others`,
//!   `DELETE /account/sessions/{id}`)
//! - Rox mail (`GET /account/mail`, `PUT /account/mail/primary-sender`, `POST /account/mail/retry`)
//! - Storage & team contributions (`GET /account/storage`, `PUT /account/storage/contribution`,
//!   `DELETE /account/storage/trash`)
//! - Team workspace (`GET /account/teams/{team_id}/workspace`, `POST /account/teams`,
//!   `POST /account/teams/join`, `POST /account/teams/{team_id}/applications/{application_id}`)

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{FromRef, Path, Request, State},
    http::{
        HeaderMap, HeaderName, HeaderValue, StatusCode,
        header::{CACHE_CONTROL, PRAGMA, USER_AGENT, X_CONTENT_TYPE_OPTIONS},
    },
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post, put},
};
use chrono::{DateTime, Utc};
use feature_flags_core::rox_account::{RoxAccountFlags, SideEffectOperation};
use rox_authorization_core::{
    models::{CredentialOrigin, RoxUserAuthentication},
    ports::RoxAuthorizationService,
};
use rox_authorization_inbound::{
    RoxAuthorizationExtractor, RoxAuthorizationState, USER_API_KEY_HEADER, UserOnly, is_program_run,
};
use rox_db_client::user::handles::{HandleError, claim_handle_for_team_in_tx};
use rox_user_id::handle::MailboxHandle;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};
use teams_core::team_service::invite_link_v2::{InviteLinkV2Keyring, TEAM_BASE_QUOTA_BYTES};
use user_quota::storage_quota::{
    PERSONAL_QUOTA_BYTES, PgStorageQuotaStore, StorageQuotaError, raise_personal_quota_to_plan,
};
use uuid::Uuid;

use crate::{
    api::{
        context::{ApiContext, AuthorizationService},
        inference_keys::{AccountIdResolver, PgAccountIdResolver},
    },
    service::{
        account_state::{self, AccountState},
        activation::record_team_created_outbox_in_tx,
        inference_keys::{
            AccountQuotasReadError, OmniRouteCoreClient, validate_app_header_not_inference_key,
        },
        owner_change::ChangeError,
        owner_membership,
        webauthn::{self, WebAuthnError},
    },
};

const FORBIDDEN_DELEGATION_HEADERS: &[&str] = &[
    "x-rox-target-account-id",
    "x-rox-acting-as-account-id",
    "x-rox-team-delegation",
    "x-rox-team-owner-view",
];

const DIAGNOSTIC_DRY_RUN_HEADER: HeaderName = HeaderName::from_static("x-rox-diagnostic-dry-run");
const MAX_DISPLAY_NAME_CHARS: usize = 120;
const MAX_BIO_CHARS: usize = 500;
const MAX_PROFILE_LINKS: usize = 10;
const MAX_PASSKEY_NAME_CHARS: usize = 100;
const MAX_TEAM_NAME_CHARS: usize = 80;
const CURRENT_SESSION_ID: &str = "current";

/// Router state for `/account/*` cabinet endpoints.
pub struct AccountCabinetState<Auth> {
    pub db: PgPool,
    pub authorization_state: RoxAuthorizationState<Auth>,
    pub account_resolver: Arc<dyn AccountIdResolver>,
    pub invite_keyring: Option<InviteLinkV2Keyring>,
    pub diagnostic_dry_run_override: Option<bool>,
    pub flags_override: Option<RoxAccountFlags>,
    account_quotas_core: Result<Arc<OmniRouteCoreClient>, AccountQuotasReadError>,
}

impl<Auth> Clone for AccountCabinetState<Auth> {
    fn clone(&self) -> Self {
        Self {
            db: self.db.clone(),
            authorization_state: self.authorization_state.clone(),
            account_resolver: self.account_resolver.clone(),
            invite_keyring: self.invite_keyring.clone(),
            diagnostic_dry_run_override: self.diagnostic_dry_run_override,
            flags_override: self.flags_override,
            account_quotas_core: self.account_quotas_core.clone(),
        }
    }
}

impl<Auth> AccountCabinetState<Auth> {
    pub fn new(
        db: PgPool,
        authorization_state: RoxAuthorizationState<Auth>,
        account_resolver: Arc<dyn AccountIdResolver>,
    ) -> Self {
        let invite_keyring = match crate::api::load_invite_link_v2_keyring_from_env() {
            Ok(keyring) => Some(keyring),
            Err(err) => {
                tracing::warn!(
                    error = %err,
                    "team invite v2 keyring unavailable for account cabinet; v2 invite creation will fail closed (503)"
                );
                None
            }
        };
        Self {
            db,
            authorization_state,
            account_resolver,
            invite_keyring,
            diagnostic_dry_run_override: None,
            flags_override: None,
            account_quotas_core: Err(AccountQuotasReadError::NotConfigured),
        }
    }

    fn effective_flags(&self) -> RoxAccountFlags {
        let mut flags = self.flags_override.unwrap_or_else(|| {
            RoxAccountFlags::from_env_lookup(|key| {
                rox_env_var::optional_read_env_var(key).ok().flatten()
            })
        });
        if let Some(override_flag) = self.diagnostic_dry_run_override {
            flags.diagnostic_dry_run_mode = override_flag;
        }
        flags
    }

    fn is_diagnostic_dry_run(&self) -> bool {
        self.effective_flags().diagnostic_dry_run_mode
    }

    fn team_invites_v2_allowed(&self) -> bool {
        self.effective_flags()
            .evaluate_side_effect(SideEffectOperation::TeamInviteV2Write, true)
            .execute_allowed
    }
}

impl AccountCabinetState<AuthorizationService> {
    pub(crate) fn from_api_context(ctx: &ApiContext) -> Self {
        let mut state = Self::new(
            ctx.db.clone(),
            ctx.authorization_state.clone(),
            Arc::new(PgAccountIdResolver::new(ctx.db.clone())),
        );
        state.account_quotas_core = OmniRouteCoreClient::from_env()
            .map_err(|_| AccountQuotasReadError::Unavailable)
            .and_then(|core| {
                core.map(Arc::new)
                    .ok_or(AccountQuotasReadError::NotConfigured)
            });
        state
    }
}

impl<Auth> FromRef<AccountCabinetState<Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &AccountCabinetState<Auth>) -> Self {
        state.authorization_state.clone()
    }
}

/// Mounts all `/account/*` cabinet routes backed by `ApiContext`.
pub(crate) fn router(state: ApiContext) -> Router<ApiContext> {
    router_with_state(AccountCabinetState::from_api_context(&state))
}

/// Builds the `/account/*` cabinet router for any [`RoxAuthorizationService`].
pub fn router_with_state<Auth, T>(state: AccountCabinetState<Auth>) -> Router<T>
where
    Auth: RoxAuthorizationService + 'static,
    T: Clone + Send + Sync + 'static,
{
    Router::new()
        .route("/account/overview", get(get_overview::<Auth>))
        .route("/account/quotas", get(get_account_quotas::<Auth>))
        .route(
            "/account/provisioning/retry",
            post(retry_provisioning::<Auth>),
        )
        .route(
            "/account/profile",
            get(get_profile::<Auth>).patch(patch_profile::<Auth>),
        )
        .route("/account/security", get(get_security::<Auth>))
        .route("/account/passkeys", post(add_passkey_rejected::<Auth>))
        .route(
            "/account/passkeys/{id}",
            patch(rename_passkey::<Auth>).delete(revoke_passkey::<Auth>),
        )
        .route(
            "/account/sessions/others",
            delete(revoke_other_sessions::<Auth>),
        )
        .route("/account/sessions/{id}", delete(revoke_session::<Auth>))
        .route("/account/mail", get(get_mail::<Auth>))
        .route(
            "/account/mail/primary-sender",
            put(put_primary_sender::<Auth>),
        )
        .route("/account/mail/retry", post(retry_mail::<Auth>))
        .route("/account/storage", get(get_storage::<Auth>))
        .route(
            "/account/storage/contribution",
            put(put_storage_contribution::<Auth>),
        )
        .route(
            "/account/storage/trash",
            delete(delete_storage_trash::<Auth>),
        )
        .route(
            "/account/teams/{team_id}/workspace",
            get(get_team_workspace::<Auth>),
        )
        .route("/account/teams", post(create_team::<Auth>))
        .route("/account/teams/join", post(join_team::<Auth>))
        .route(
            "/account/teams/{team_id}/applications/{application_id}",
            post(review_team_application::<Auth>),
        )
        .layer(middleware::from_fn(
            reject_inference_key_in_app_api_key_header,
        ))
        .with_state(state)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CabinetErrorResponse {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reference_code: Option<String>,
}

#[derive(Debug)]
struct CabinetError {
    status: StatusCode,
    code: &'static str,
    message: String,
    reference_code: Option<String>,
}

impl CabinetError {
    fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
            reference_code: None,
        }
    }

    fn forbidden(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(StatusCode::FORBIDDEN, code, message)
    }

    fn bad_request(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, code, message)
    }

    fn not_found(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, code, message)
    }

    fn conflict(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, code, message)
    }

    fn internal(context: &'static str, err: impl std::fmt::Debug) -> Self {
        let ref_code = format!(
            "CAB-{}",
            &Uuid::now_v7().simple().to_string()[..8].to_ascii_uppercase()
        );
        tracing::error!(error = ?err, reference_code = %ref_code, "{context}");
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            code: "internal_error",
            message: "internal account cabinet error".to_owned(),
            reference_code: Some(ref_code),
        }
    }
}

impl IntoResponse for CabinetError {
    fn into_response(self) -> Response {
        let mut resp = (
            self.status,
            Json(CabinetErrorResponse {
                code: self.code.to_owned(),
                message: self.message,
                reference_code: self.reference_code,
            }),
        )
            .into_response();
        apply_no_store_headers(&mut resp);
        resp
    }
}

fn apply_no_store_headers(response: &mut Response) {
    let headers = response.headers_mut();
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(PRAGMA, HeaderValue::from_static("no-cache"));
    headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
}

fn json_no_store<T: Serialize>(status: StatusCode, body: T) -> Response {
    let mut resp = (status, Json(body)).into_response();
    apply_no_store_headers(&mut resp);
    resp
}

async fn reject_inference_key_in_app_api_key_header(request: Request, next: Next) -> Response {
    if let Some(presented) = request
        .headers()
        .get(USER_API_KEY_HEADER)
        .and_then(|v| v.to_str().ok())
        && validate_app_header_not_inference_key(presented).is_err()
    {
        return CabinetError::forbidden(
            "cross_domain_key_rejected",
            "inference keys cannot authenticate account cabinet requests",
        )
        .into_response();
    }
    next.run(request).await
}

struct AuthenticatedAccount {
    account_id: Uuid,
    user_id: String,
    email: String,
}

async fn authorize_account_holder<Auth>(
    state: &AccountCabinetState<Auth>,
    user: &RoxUserAuthentication,
    headers: &HeaderMap,
) -> Result<AuthenticatedAccount, CabinetError> {
    if matches!(
        user.origin,
        CredentialOrigin::AccountManager(_)
            | CredentialOrigin::ScopedMacroApiJwt
            | CredentialOrigin::Bot
            | CredentialOrigin::Harness
            | CredentialOrigin::Internal
    ) {
        return Err(CabinetError::forbidden(
            "delegated_access_forbidden",
            "only direct human account sessions may access the account cabinet",
        ));
    }

    if is_program_run(user.attribution(), headers) {
        return Err(CabinetError::forbidden(
            "delegated_access_forbidden",
            "program and agent runs cannot manage personal account settings",
        ));
    }

    if FORBIDDEN_DELEGATION_HEADERS
        .iter()
        .any(|header| headers.contains_key(*header))
    {
        return Err(CabinetError::forbidden(
            "delegated_access_forbidden",
            "delegated account access headers are forbidden",
        ));
    }

    let account_id = state
        .account_resolver
        .resolve_account_id(user)
        .await
        .map_err(|err| CabinetError::internal("failed to resolve account_id", err))?
        .ok_or_else(|| CabinetError::not_found("account_not_found", "account not found"))?;

    let user_id = user.user_context.user_id.clone();
    let email = user_id
        .strip_prefix("macro|")
        .unwrap_or(&user_id)
        .trim()
        .to_ascii_lowercase();

    Ok(AuthenticatedAccount {
        account_id,
        user_id,
        email,
    })
}

// ============================================================================
// Wire DTOs (exact camelCase contract matching apps/web rox-account/types.ts)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MailProvisionStatus {
    Reserved,
    InboundReadyOutboundPending,
    SendReady,
    SetupRequired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProfileVisibility {
    Private,
    Public,
}

impl ProfileVisibility {
    fn as_str(self) -> &'static str {
        match self {
            Self::Private => "private",
            Self::Public => "public",
        }
    }

    fn parse(raw: &str) -> Self {
        if raw.eq_ignore_ascii_case("public") {
            Self::Public
        } else {
            Self::Private
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DmPolicy {
    Everyone,
    Requests,
    Friends,
    Nobody,
}

impl DmPolicy {
    fn as_str(self) -> &'static str {
        match self {
            Self::Everyone => "everyone",
            Self::Requests => "requests",
            Self::Friends => "friends",
            Self::Nobody => "nobody",
        }
    }

    fn parse(raw: &str) -> Self {
        match raw.to_ascii_lowercase().as_str() {
            "everyone" => Self::Everyone,
            "friends" => Self::Friends,
            "nobody" => Self::Nobody,
            _ => Self::Requests,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProvisioningDelayNotice {
    pub reason: String,
    pub reference_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewStorageSummary {
    pub quota_bytes: i64,
    pub used_personal_bytes: i64,
    pub team_used_from_my_share_bytes: i64,
    pub free_bytes: i64,
    pub pilot_pool_note: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum InferenceKeySummary {
    ReadyToClaim {
        #[serde(rename = "keyId")]
        key_id: String,
    },
    Active {
        #[serde(rename = "activeCount")]
        active_count: u64,
    },
    NotConfigured,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewSnapshot {
    pub account_id: String,
    pub plan_tier: String,
    pub plan_source: String,
    pub plan_expires_at: Option<DateTime<Utc>>,
    pub subscription_tier: String,
    pub display_name: String,
    pub handle: String,
    pub rox_email: String,
    pub profile_visibility: ProfileVisibility,
    pub passkey_count: i64,
    pub mail_status: MailProvisionStatus,
    pub storage: OverviewStorageSummary,
    pub inference_key_summary: InferenceKeySummary,
    pub next_reset_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delay_notice: Option<ProvisioningDelayNotice>,
    pub needs_setup: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public_bio: Option<String>,
    pub show_rox_email: bool,
    pub account_state: AccountState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishedChannelSummary {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub published: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfilePrivacySnapshot {
    pub account_id: String,
    pub display_name: String,
    pub handle: String,
    pub rox_email: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avatar_url: Option<String>,
    pub bio: String,
    pub links: Vec<String>,
    pub visibility: ProfileVisibility,
    pub show_rox_email: bool,
    pub allow_indexing: bool,
    pub published_channels: Vec<PublishedChannelSummary>,
    pub dm_policy: DmPolicy,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateProfilePrivacyRequest {
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub bio: Option<String>,
    #[serde(default)]
    pub links: Option<Vec<String>>,
    #[serde(default)]
    pub visibility: Option<ProfileVisibility>,
    #[serde(default)]
    pub show_rox_email: Option<bool>,
    #[serde(default)]
    pub allow_indexing: Option<bool>,
    #[serde(default)]
    pub dm_policy: Option<DmPolicy>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PasskeyItem {
    pub id: String,
    pub name: String,
    pub created_at: String,
    pub last_used_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveSessionItem {
    pub id: String,
    pub device_label: String,
    pub location_hint: String,
    pub last_active_at: String,
    pub current: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityDevicesSnapshot {
    pub account_id: String,
    pub external_sign_in_email: String,
    pub passkeys: Vec<PasskeyItem>,
    pub sessions: Vec<ActiveSessionItem>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PasskeyNameRequest {
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MailInboundStatus {
    Working,
    Reserved,
    SetupRequired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MailOutboundStatus {
    Working,
    Configuring,
    SetupRequired,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalInboxItem {
    pub id: String,
    pub provider: String,
    pub address: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoxMailSnapshot {
    pub account_id: String,
    pub rox_address: String,
    pub inbound_status: MailInboundStatus,
    pub outbound_status: MailOutboundStatus,
    pub forwarding_only: bool,
    pub external_inboxes: Vec<ExternalInboxItem>,
    pub primary_sender: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_reference_code: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetPrimarySenderRequest {
    pub address: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LargeFileItem {
    pub id: String,
    pub name: String,
    pub size_bytes: i64,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoragePersonalSnapshot {
    pub quota_bytes: i64,
    pub used_personal_bytes: i64,
    pub trash_bytes: i64,
    pub upload_reserve_bytes: i64,
    pub team_used_from_my_share_bytes: i64,
    pub free_bytes: i64,
    pub pilot_pool_note: bool,
    pub consented_cap_bytes: i64,
    pub team_base_quota_bytes: i64,
    pub team_other_members_contribution_bytes: i64,
    pub team_current_used_bytes: i64,
    pub large_files: Vec<LargeFileItem>,
    pub trash_items_count: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateStorageContributionRequest {
    #[serde(alias = "consentedCapBytes")]
    pub consented_cap_bytes: i64,
    #[serde(default, alias = "teamId")]
    pub team_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TeamViewerRole {
    Owner,
    Admin,
    Member,
}

impl TeamViewerRole {
    fn parse(raw: &str) -> Option<Self> {
        match raw.to_ascii_lowercase().as_str() {
            "owner" => Some(Self::Owner),
            "admin" => Some(Self::Admin),
            "member" => Some(Self::Member),
            _ => None,
        }
    }

    fn is_admin(self) -> bool {
        matches!(self, Self::Owner | Self::Admin)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamPublishedChannel {
    pub id: String,
    pub name: String,
    pub slug: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamJoinApplicationItem {
    pub id: String,
    pub handle: String,
    pub display_name: String,
    pub requested_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamSharedDriveSummary {
    pub base_quota_bytes: i64,
    pub total_member_contribution_bytes: i64,
    pub contributor_count: i64,
    pub used_bytes: i64,
    pub free_bytes: i64,
    pub deficit_bytes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamWorkspaceSnapshot {
    pub team_id: String,
    pub team_name: String,
    pub handle: String,
    pub viewer_role: TeamViewerRole,
    pub visibility: ProfileVisibility,
    pub published_channels: Vec<TeamPublishedChannel>,
    pub invite_code: String,
    pub applications: Vec<TeamJoinApplicationItem>,
    pub shared_drive: TeamSharedDriveSummary,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateTeamRequest {
    pub name: String,
    pub handle: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct JoinTeamRequest {
    pub invite: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ApplicationDecision {
    Approve,
    Reject,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviewApplicationRequest {
    pub decision: ApplicationDecision,
}

// ============================================================================
// 1. Overview & Provisioning Retry
// ============================================================================

async fn get_overview<Auth>(
    State(state): State<AccountCabinetState<Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
) -> Response
where
    Auth: RoxAuthorizationService,
{
    let caller = match authorize_account_holder(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return err.into_response(),
    };

    let flags = state.effective_flags();
    match load_overview_snapshot(&state.db, &caller, flags).await {
        Ok(snapshot) => json_no_store(StatusCode::OK, snapshot),
        Err(err) => err.into_response(),
    }
}

async fn get_account_quotas<Auth>(
    State(state): State<AccountCabinetState<Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
) -> Response
where
    Auth: RoxAuthorizationService,
{
    let caller = match authorize_account_holder(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return err.into_response(),
    };

    let result = match state.account_quotas_core {
        Ok(core) => core.read_account_quotas(caller.account_id).await,
        Err(err) => Err(err),
    };
    match result {
        Ok(snapshot) => json_no_store(StatusCode::OK, snapshot),
        Err(AccountQuotasReadError::NotConfigured) => CabinetError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "account_quotas_not_configured",
            "account quota service is not configured",
        )
        .into_response(),
        Err(AccountQuotasReadError::Unavailable) => CabinetError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "account_quotas_unavailable",
            "account quota service is unavailable",
        )
        .into_response(),
    }
}

async fn retry_provisioning<Auth>(
    State(state): State<AccountCabinetState<Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
) -> Response
where
    Auth: RoxAuthorizationService,
{
    let caller = match authorize_account_holder(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return err.into_response(),
    };

    if let Err(err) = ensure_account_retryable(&state.db, caller.account_id).await {
        return err.into_response();
    }

    let dry_run = state.is_diagnostic_dry_run();
    if !dry_run {
        if let Err(err) = sqlx::query(
            r#"
            UPDATE provisioning_operations
            SET state = 'pending',
                next_retry_at = NULL,
                lease_until = NULL,
                error_code = NULL,
                updated_at = NOW()
            WHERE owner_kind = 'account'
              AND owner_id = $1
              AND state IN ('retryable', 'blocked', 'unknown')
            "#,
        )
        .bind(caller.account_id)
        .execute(&state.db)
        .await
        {
            return CabinetError::internal("failed to reset provisioning operations", err)
                .into_response();
        }
    }

    let flags = state.effective_flags();
    match load_overview_snapshot(&state.db, &caller, flags).await {
        Ok(snapshot) => {
            let mut resp = json_no_store(StatusCode::OK, snapshot);
            if dry_run {
                resp.headers_mut()
                    .insert(DIAGNOSTIC_DRY_RUN_HEADER, HeaderValue::from_static("true"));
            }
            resp
        }
        Err(err) => err.into_response(),
    }
}

async fn ensure_account_retryable(db: &PgPool, account_id: Uuid) -> Result<(), CabinetError> {
    let status = sqlx::query_scalar::<_, String>("SELECT status FROM accounts WHERE id = $1")
        .bind(account_id)
        .fetch_optional(db)
        .await
        .map_err(|err| CabinetError::internal("failed to load account status", err))?
        .ok_or_else(|| CabinetError::not_found("account_not_found", "account not found"))?;

    if matches!(status.as_str(), "closed" | "suspended") {
        return Err(CabinetError::conflict(
            "account_not_retryable",
            "provisioning cannot be retried for a closed or suspended account",
        ));
    }
    Ok(())
}

async fn load_account_handle(db: &PgPool, account_id: Uuid) -> Result<String, CabinetError> {
    if let Some(handle) = sqlx::query_scalar::<_, String>(
        r#"
        SELECT normalized
        FROM handles
        WHERE owner_kind = 'account'
          AND account_id = $1
          AND state = 'active'
        LIMIT 1
        "#,
    )
    .bind(account_id)
    .fetch_optional(db)
    .await
    .map_err(|err| CabinetError::internal("failed to load account handle", err))?
    {
        return Ok(handle);
    }

    if let Some(handle) =
        sqlx::query_scalar::<_, String>("SELECT handle FROM rox_mailboxes WHERE account_id = $1")
            .bind(account_id)
            .fetch_optional(db)
            .await
            .map_err(|err| CabinetError::internal("failed to load mailbox handle", err))?
    {
        return Ok(handle);
    }

    let legacy_claimed = sqlx::query_scalar::<_, String>(
        r#"
        SELECT mu.username
        FROM account_user_links l
        INNER JOIN rox_user mu ON mu.id = l.rox_user_id
        WHERE l.account_id = $1
          AND mu.mailbox_handle_claimed_at IS NOT NULL
        ORDER BY l.is_primary DESC, l.created_at ASC
        LIMIT 1
        "#,
    )
    .bind(account_id)
    .fetch_optional(db)
    .await
    .map_err(|err| CabinetError::internal("failed to load legacy claimed handle", err))?;

    Ok(legacy_claimed.unwrap_or_default())
}

async fn resolve_safe_display_name(
    db: &PgPool,
    caller: &AuthenticatedAccount,
    profile_display_name: Option<&str>,
    handle: &str,
) -> Result<String, CabinetError> {
    if let Some(name) = profile_display_name
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Ok(name.to_owned());
    }

    // Read optional User.name, rejecting anything that looks like an email address so external
    // sign-in emails can never leak into public or overview projections.
    let user_name = sqlx::query_scalar::<_, Option<String>>(
        r#"
        SELECT u.name
        FROM "User" u
        WHERE u.id = $1
        LIMIT 1
        "#,
    )
    .bind(&caller.user_id)
    .fetch_optional(db)
    .await
    .map_err(|err| CabinetError::internal("failed to load user display name", err))?
    .flatten();

    if let Some(name) = user_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.contains('@'))
    {
        return Ok(name.to_owned());
    }

    if !handle.is_empty() {
        return Ok(handle.to_owned());
    }
    Ok("Rox User".to_owned())
}

struct ProvisioningOpRow {
    resource_kind: String,
    slot: String,
    operation_id: Uuid,
    state: String,
    external_id: Option<String>,
    next_retry_at: Option<DateTime<Utc>>,
    error_code: Option<String>,
}

async fn load_account_provisioning_ops(
    db: &PgPool,
    account_id: Uuid,
) -> Result<Vec<ProvisioningOpRow>, CabinetError> {
    let rows = sqlx::query(
        r#"
        SELECT resource_kind, slot, operation_id, state, external_id, next_retry_at, error_code
        FROM provisioning_operations
        WHERE owner_kind = 'account'
          AND owner_id = $1
        ORDER BY resource_kind ASC, slot ASC
        "#,
    )
    .bind(account_id)
    .fetch_all(db)
    .await
    .map_err(|err| CabinetError::internal("failed to load provisioning operations", err))?;

    rows.into_iter()
        .map(|row| {
            Ok(ProvisioningOpRow {
                resource_kind: row
                    .try_get("resource_kind")
                    .map_err(|err| CabinetError::internal("invalid provisioning row", err))?,
                slot: row
                    .try_get("slot")
                    .map_err(|err| CabinetError::internal("invalid provisioning row", err))?,
                operation_id: row
                    .try_get("operation_id")
                    .map_err(|err| CabinetError::internal("invalid provisioning row", err))?,
                state: row
                    .try_get("state")
                    .map_err(|err| CabinetError::internal("invalid provisioning row", err))?,
                external_id: row
                    .try_get("external_id")
                    .map_err(|err| CabinetError::internal("invalid provisioning row", err))?,
                next_retry_at: row
                    .try_get("next_retry_at")
                    .map_err(|err| CabinetError::internal("invalid provisioning row", err))?,
                error_code: row
                    .try_get("error_code")
                    .map_err(|err| CabinetError::internal("invalid provisioning row", err))?,
            })
        })
        .collect()
}

async fn load_overview_snapshot(
    db: &PgPool,
    caller: &AuthenticatedAccount,
    flags: RoxAccountFlags,
) -> Result<OverviewSnapshot, CabinetError> {
    let account_state = account_state::read_account_state(db, caller.account_id, flags)
        .await
        .map_err(|err| CabinetError::internal("failed to load account state", err))?
        .ok_or_else(|| CabinetError::not_found("account_not_found", "account not found"))?;

    let account_status = account_state.stage.as_str().to_owned();
    let entitlement = account_state.entitlement.as_ref();
    let plan_tier = entitlement
        .map(|value| value.plan_tier.clone())
        .unwrap_or_else(|| account_state.plan_tier.clone());
    let plan_source = entitlement
        .map(|value| value.source.clone())
        .unwrap_or_else(|| "account".to_owned());
    let plan_expires_at = entitlement.and_then(|value| value.expires_at);
    let subscription_tier = entitlement
        .map(|value| value.subscription_tier.clone())
        .unwrap_or_else(|| plan_tier.clone());

    let handle = load_account_handle(db, caller.account_id).await?;
    let rox_email = if handle.is_empty() {
        String::new()
    } else {
        format!("{handle}@rox.one")
    };

    let profile_row = sqlx::query(
        r#"
        SELECT visibility, display_name, bio, show_rox_email
        FROM public_profiles
        WHERE owner_kind = 'account'
          AND owner_id = $1
        "#,
    )
    .bind(caller.account_id)
    .fetch_optional(db)
    .await
    .map_err(|err| CabinetError::internal("failed to load public profile", err))?;

    let (profile_visibility, profile_display_name, public_bio, show_rox_email) = match profile_row {
        Some(row) => {
            let vis: String = row.try_get("visibility").unwrap_or_default();
            let disp: Option<String> = row.try_get("display_name").unwrap_or(None);
            let bio: Option<String> = row.try_get("bio").unwrap_or(None);
            let show_email: bool = row.try_get("show_rox_email").unwrap_or(false);
            (
                ProfileVisibility::parse(&vis),
                disp,
                bio.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()),
                show_email,
            )
        }
        None => (ProfileVisibility::Private, None, None, false),
    };

    let display_name =
        resolve_safe_display_name(db, caller, profile_display_name.as_deref(), &handle).await?;

    let passkey_count = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT COUNT(*)::bigint
        FROM webauthn_credentials
        WHERE account_id = $1
          AND revoked_at IS NULL
        "#,
    )
    .bind(caller.account_id)
    .fetch_one(db)
    .await
    .map_err(|err| CabinetError::internal("failed to count passkeys", err))?;

    let ops = load_account_provisioning_ops(db, caller.account_id).await?;

    let mailbox_row = sqlx::query(
        "SELECT state, inbound_ready, outbound_ready FROM rox_mailboxes WHERE account_id = $1",
    )
    .bind(caller.account_id)
    .fetch_optional(db)
    .await
    .map_err(|err| CabinetError::internal("failed to load rox mailbox", err))?;

    let mailbox_op = ops.iter().find(|op| op.resource_kind == "mailbox");
    let mail_status = derive_mail_provision_status(
        mailbox_row.as_ref(),
        mailbox_op.map(|op| op.state.as_str()),
        !handle.is_empty(),
    );

    let storage_snapshot = load_storage_snapshot(db, caller, Some(&plan_tier)).await?;
    let storage = OverviewStorageSummary {
        quota_bytes: storage_snapshot.quota_bytes,
        used_personal_bytes: storage_snapshot.used_personal_bytes,
        team_used_from_my_share_bytes: storage_snapshot.team_used_from_my_share_bytes,
        free_bytes: storage_snapshot.free_bytes,
        pilot_pool_note: storage_snapshot.pilot_pool_note,
    };

    let inference_key_summary = derive_inference_key_summary(&ops);

    let next_reset_at = ops
        .iter()
        .filter_map(|op| op.next_retry_at)
        .min()
        .map(|ts| ts.to_rfc3339());

    let delay_notice = ops
        .iter()
        .find(|op| matches!(op.state.as_str(), "retryable" | "blocked" | "unknown"))
        .map(|op| ProvisioningDelayNotice {
            reason: format_provisioning_delay_reason(&op.resource_kind, op.error_code.as_deref()),
            reference_code: format!(
                "PROV-{}",
                &op.operation_id.simple().to_string()[..8].to_ascii_uppercase()
            ),
        });

    let needs_setup = account_status != "active"
        || handle.is_empty()
        || passkey_count == 0
        || mail_status == MailProvisionStatus::SetupRequired;

    Ok(OverviewSnapshot {
        account_id: caller.account_id.to_string(),
        plan_tier,
        plan_source,
        plan_expires_at,
        subscription_tier,
        display_name,
        handle,
        rox_email,
        profile_visibility,
        passkey_count,
        mail_status,
        storage,
        inference_key_summary,
        next_reset_at,
        delay_notice,
        needs_setup,
        public_bio,
        show_rox_email,
        account_state,
    })
}

fn derive_mail_provision_status(
    mailbox_row: Option<&sqlx::postgres::PgRow>,
    op_state: Option<&str>,
    has_handle: bool,
) -> MailProvisionStatus {
    if let Some(row) = mailbox_row {
        let state: String = row.try_get("state").unwrap_or_default();
        let inbound_ready: bool = row.try_get("inbound_ready").unwrap_or(false);
        let outbound_ready: bool = row.try_get("outbound_ready").unwrap_or(false);
        if outbound_ready || state == "outbound_ready" {
            return MailProvisionStatus::SendReady;
        }
        if inbound_ready || state == "inbound_ready" {
            return MailProvisionStatus::InboundReadyOutboundPending;
        }
        if state == "reserved" {
            return MailProvisionStatus::Reserved;
        }
        return MailProvisionStatus::SetupRequired;
    }

    match op_state {
        Some("ready") => MailProvisionStatus::SendReady,
        Some("pending" | "processing" | "retryable") => MailProvisionStatus::Reserved,
        Some("blocked" | "unknown" | "revoked") => MailProvisionStatus::SetupRequired,
        _ if has_handle => MailProvisionStatus::Reserved,
        _ => MailProvisionStatus::SetupRequired,
    }
}

fn derive_inference_key_summary(ops: &[ProvisioningOpRow]) -> InferenceKeySummary {
    let ready_ops: Vec<&ProvisioningOpRow> = ops
        .iter()
        .filter(|op| op.resource_kind == "inference_key" && op.state == "ready")
        .collect();

    if ready_ops.is_empty() {
        return InferenceKeySummary::NotConfigured;
    }

    if let Some(default_op) = ready_ops.iter().find(|op| op.slot == "default")
        && let Some(ext_id) = default_op.external_id.as_deref().filter(|s| !s.is_empty())
    {
        return InferenceKeySummary::ReadyToClaim {
            key_id: ext_id.to_owned(),
        };
    }

    InferenceKeySummary::Active {
        active_count: ready_ops.len() as u64,
    }
}

fn format_provisioning_delay_reason(resource_kind: &str, error_code: Option<&str>) -> String {
    let label = match resource_kind {
        "mailbox" => "Rox Mail provisioning",
        "drive_folder" => "Personal storage provisioning",
        "inference_key" => "Inference API key provisioning",
        "starter_content" => "Starter workspace setup",
        "starter_channel" => "Welcome channel setup",
        _ => "Account resource provisioning",
    };
    match error_code.map(str::trim).filter(|s| !s.is_empty()) {
        Some(code) => format!("{label} is delayed ({code})."),
        None => format!("{label} is still in progress."),
    }
}

// ============================================================================
// 2. Profile & Privacy
// ============================================================================

async fn get_profile<Auth>(
    State(state): State<AccountCabinetState<Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
) -> Response
where
    Auth: RoxAuthorizationService,
{
    let caller = match authorize_account_holder(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return err.into_response(),
    };

    match load_profile_snapshot(&state.db, &caller).await {
        Ok(snapshot) => json_no_store(StatusCode::OK, snapshot),
        Err(err) => err.into_response(),
    }
}

async fn patch_profile<Auth>(
    State(state): State<AccountCabinetState<Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Json(body): Json<UpdateProfilePrivacyRequest>,
) -> Response
where
    Auth: RoxAuthorizationService,
{
    let caller = match authorize_account_holder(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return err.into_response(),
    };

    if let Some(ref name) = body.display_name
        && name.trim().chars().count() > MAX_DISPLAY_NAME_CHARS
    {
        return CabinetError::bad_request(
            "invalid_display_name",
            format!("display name must be at most {MAX_DISPLAY_NAME_CHARS} characters"),
        )
        .into_response();
    }

    if let Some(ref bio) = body.bio
        && bio.trim().chars().count() > MAX_BIO_CHARS
    {
        return CabinetError::bad_request(
            "invalid_bio",
            format!("bio must be at most {MAX_BIO_CHARS} characters"),
        )
        .into_response();
    }

    let validated_links: Option<serde_json::Value> = match body.links {
        Some(raw_links) => {
            if raw_links.len() > MAX_PROFILE_LINKS {
                return CabinetError::bad_request(
                    "too_many_links",
                    format!("at most {MAX_PROFILE_LINKS} profile links are allowed"),
                )
                .into_response();
            }
            let mut normalized = Vec::with_capacity(raw_links.len());
            for link in raw_links {
                let trimmed = link.trim();
                if !is_safe_https_url(trimmed) {
                    return CabinetError::bad_request(
                        "invalid_profile_link",
                        "profile links must use https:// with a valid hostname",
                    )
                    .into_response();
                }
                normalized.push(trimmed.to_owned());
            }
            match serde_json::to_value(normalized) {
                Ok(v) => Some(v),
                Err(err) => {
                    return CabinetError::internal("failed to serialize links", err)
                        .into_response();
                }
            }
        }
        None => None,
    };

    let display_name = body.display_name.map(|s| s.trim().to_owned());
    let bio = body.bio.map(|s| s.trim().to_owned());
    let visibility_str = body.visibility.map(ProfileVisibility::as_str);
    let dm_policy_str = body.dm_policy.map(DmPolicy::as_str);

    // Ensure row exists with safe closed defaults, then apply partial updates atomically.
    let mut tx = match state.db.begin().await {
        Ok(tx) => tx,
        Err(err) => return CabinetError::internal("failed to begin tx", err).into_response(),
    };

    if let Err(err) = sqlx::query(
        r#"
        INSERT INTO public_profiles (
            owner_kind, owner_id, visibility, show_rox_email, allow_indexing, dm_policy
        )
        VALUES ('account', $1, 'private', FALSE, FALSE, 'requests')
        ON CONFLICT (owner_kind, owner_id) DO NOTHING
        "#,
    )
    .bind(caller.account_id)
    .execute(&mut *tx)
    .await
    {
        return CabinetError::internal("failed to ensure public profile", err).into_response();
    }

    if let Err(err) = sqlx::query(
        r#"
        UPDATE public_profiles
        SET display_name = COALESCE($2, display_name),
            bio = COALESCE($3, bio),
            links = COALESCE($4, links),
            visibility = COALESCE($5, visibility),
            show_rox_email = COALESCE($6, show_rox_email),
            allow_indexing = COALESCE($7, allow_indexing),
            dm_policy = COALESCE($8, dm_policy),
            version = version + 1,
            updated_at = NOW()
        WHERE owner_kind = 'account'
          AND owner_id = $1
        "#,
    )
    .bind(caller.account_id)
    .bind(display_name)
    .bind(bio)
    .bind(validated_links)
    .bind(visibility_str)
    .bind(body.show_rox_email)
    .bind(body.allow_indexing)
    .bind(dm_policy_str)
    .execute(&mut *tx)
    .await
    {
        return CabinetError::internal("failed to update public profile", err).into_response();
    }

    if let Err(err) = tx.commit().await {
        return CabinetError::internal("failed to commit profile update", err).into_response();
    }

    match load_profile_snapshot(&state.db, &caller).await {
        Ok(snapshot) => json_no_store(StatusCode::OK, snapshot),
        Err(err) => err.into_response(),
    }
}

fn is_safe_https_url(raw: &str) -> bool {
    url::Url::parse(raw)
        .ok()
        .is_some_and(|parsed| parsed.scheme() == "https" && parsed.host_str().is_some())
}

async fn load_profile_snapshot(
    db: &PgPool,
    caller: &AuthenticatedAccount,
) -> Result<ProfilePrivacySnapshot, CabinetError> {
    let handle = load_account_handle(db, caller.account_id).await?;
    let rox_email = if handle.is_empty() {
        String::new()
    } else {
        format!("{handle}@rox.one")
    };

    let row = sqlx::query(
        r#"
        SELECT visibility, display_name, bio, avatar_public_url, links,
               show_rox_email, allow_indexing, dm_policy
        FROM public_profiles
        WHERE owner_kind = 'account'
          AND owner_id = $1
        "#,
    )
    .bind(caller.account_id)
    .fetch_optional(db)
    .await
    .map_err(|err| CabinetError::internal("failed to load public profile", err))?;

    let (
        visibility,
        raw_display_name,
        bio,
        avatar_url,
        links,
        show_rox_email,
        allow_indexing,
        dm_policy,
    ) = match row {
        Some(row) => {
            let vis: String = row.try_get("visibility").unwrap_or_default();
            let disp: Option<String> = row.try_get("display_name").unwrap_or(None);
            let bio: Option<String> = row.try_get("bio").unwrap_or(None);
            let avatar: Option<String> = row.try_get("avatar_public_url").unwrap_or(None);
            let links_json: serde_json::Value =
                row.try_get("links").unwrap_or(serde_json::json!([]));
            let links: Vec<String> = serde_json::from_value(links_json).unwrap_or_default();
            let show_email: bool = row.try_get("show_rox_email").unwrap_or(false);
            let allow_idx: bool = row.try_get("allow_indexing").unwrap_or(false);
            let dm: String = row.try_get("dm_policy").unwrap_or_default();
            (
                ProfileVisibility::parse(&vis),
                disp,
                bio.unwrap_or_default(),
                avatar.filter(|s| !s.trim().is_empty()),
                links,
                show_email,
                allow_idx,
                DmPolicy::parse(&dm),
            )
        }
        None => (
            ProfileVisibility::Private,
            None,
            String::new(),
            None,
            Vec::new(),
            false,
            false,
            DmPolicy::Requests,
        ),
    };

    let display_name =
        resolve_safe_display_name(db, caller, raw_display_name.as_deref(), &handle).await?;

    let channel_rows = sqlx::query(
        r#"
        SELECT id, title, slug, published_at, unpublished_at
        FROM published_channels
        WHERE owner_kind = 'account'
          AND owner_id = $1
        ORDER BY created_at ASC
        "#,
    )
    .bind(caller.account_id)
    .fetch_all(db)
    .await
    .map_err(|err| CabinetError::internal("failed to load published channels", err))?;

    let published_channels = channel_rows
        .into_iter()
        .filter_map(|row| {
            let id: Uuid = row.try_get("id").ok()?;
            let name: String = row.try_get("title").ok()?;
            let slug: String = row.try_get("slug").ok()?;
            let published_at: Option<DateTime<Utc>> = row.try_get("published_at").ok()?;
            let unpublished_at: Option<DateTime<Utc>> = row.try_get("unpublished_at").ok()?;
            Some(PublishedChannelSummary {
                id: id.to_string(),
                name,
                slug,
                published: published_at.is_some() && unpublished_at.is_none(),
            })
        })
        .collect();

    Ok(ProfilePrivacySnapshot {
        account_id: caller.account_id.to_string(),
        display_name,
        handle,
        rox_email,
        avatar_url,
        bio,
        links,
        visibility,
        show_rox_email,
        allow_indexing,
        published_channels,
        dm_policy,
    })
}

// ============================================================================
// 3. Security, Passkeys & Sessions
// ============================================================================

async fn get_security<Auth>(
    State(state): State<AccountCabinetState<Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
) -> Response
where
    Auth: RoxAuthorizationService,
{
    let caller = match authorize_account_holder(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return err.into_response(),
    };

    let external_sign_in_email = sqlx::query_scalar::<_, String>(
        r#"
        SELECT mu.email
        FROM account_user_links l
        INNER JOIN rox_user mu ON mu.id = l.rox_user_id
        WHERE l.account_id = $1
        ORDER BY l.is_primary DESC, l.created_at ASC
        LIMIT 1
        "#,
    )
    .bind(caller.account_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|err| CabinetError::internal("failed to load sign-in email", err));

    let external_sign_in_email = match external_sign_in_email {
        Ok(Some(email)) => email,
        Ok(None) => caller.email.clone(),
        Err(err) => return err.into_response(),
    };

    let passkey_rows = match sqlx::query(
        r#"
        SELECT id, label, transports, backup_state, created_at, last_used_at
        FROM webauthn_credentials
        WHERE account_id = $1
          AND revoked_at IS NULL
        ORDER BY created_at ASC
        "#,
    )
    .bind(caller.account_id)
    .fetch_all(&state.db)
    .await
    {
        Ok(rows) => rows,
        Err(err) => {
            return CabinetError::internal("failed to list passkeys", err).into_response();
        }
    };

    let passkeys: Vec<PasskeyItem> = passkey_rows
        .into_iter()
        .filter_map(|row| {
            let id: Uuid = row.try_get("id").ok()?;
            let label: Option<String> = row.try_get("label").ok()?;
            let transports: Vec<String> = row.try_get("transports").unwrap_or_default();
            let backup_state: bool = row.try_get("backup_state").unwrap_or(false);
            let created_at: DateTime<Utc> = row.try_get("created_at").ok()?;
            let last_used_at: Option<DateTime<Utc>> = row.try_get("last_used_at").ok()?;
            let device_hint = if !transports.is_empty() {
                Some(transports.join(", "))
            } else if backup_state {
                Some("Synced passkey".to_owned())
            } else {
                None
            };
            Some(PasskeyItem {
                id: id.to_string(),
                name: label
                    .map(|s| s.trim().to_owned())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "Passkey".to_owned()),
                created_at: created_at.to_rfc3339(),
                last_used_at: last_used_at.map(|ts| ts.to_rfc3339()),
                device_hint,
            })
        })
        .collect();

    let device_label = headers
        .get(USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|ua| ua.chars().take(64).collect::<String>())
        .unwrap_or_else(|| "Current browser session".to_owned());

    let mut sessions = vec![ActiveSessionItem {
        id: CURRENT_SESSION_ID.to_owned(),
        device_label,
        location_hint: "Current session".to_owned(),
        last_active_at: Utc::now().to_rfc3339(),
        current: true,
    }];

    if let Ok(reg_rows) = sqlx::query(
        r#"
        SELECT token_hash, created_at
        FROM rox_registration_sessions
        WHERE account_id = $1
          AND consumed_at IS NULL
          AND expires_at > NOW()
        ORDER BY created_at DESC
        "#,
    )
    .bind(caller.account_id)
    .fetch_all(&state.db)
    .await
    {
        for row in reg_rows {
            if let (Ok(token_hash), Ok(created_at)) = (
                row.try_get::<Vec<u8>, _>("token_hash"),
                row.try_get::<DateTime<Utc>, _>("created_at"),
            ) {
                sessions.push(ActiveSessionItem {
                    id: opaque_registration_session_id(&token_hash),
                    device_label: "Pending registration session".to_owned(),
                    location_hint: "Pre-passkey session".to_owned(),
                    last_active_at: created_at.to_rfc3339(),
                    current: false,
                });
            }
        }
    }

    json_no_store(
        StatusCode::OK,
        SecurityDevicesSnapshot {
            account_id: caller.account_id.to_string(),
            external_sign_in_email,
            passkeys,
            sessions,
        },
    )
}

fn opaque_registration_session_id(token_hash: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"rox-cabinet-session-id:");
    hasher.update(token_hash);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(20);
    out.push_str("reg-");
    for byte in &digest[..8] {
        use std::fmt::Write;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

async fn add_passkey_rejected<Auth>(
    State(state): State<AccountCabinetState<Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Json(_body): Json<PasskeyNameRequest>,
) -> Response
where
    Auth: RoxAuthorizationService,
{
    if let Err(err) = authorize_account_holder(&state, &auth.authorization, &headers).await {
        return err.into_response();
    }

    CabinetError::new(
        StatusCode::UNPROCESSABLE_ENTITY,
        "webauthn_ceremony_required",
        "Passkeys cannot be created without cryptographic WebAuthn verification. Start a challenge at POST /login/passkey/challenge (or /login/passwordless/passkey/challenge) and complete registration at /login/passkey/register (or /login/passwordless/passkey).",
    )
    .into_response()
}

async fn rename_passkey<Auth>(
    State(state): State<AccountCabinetState<Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path(raw_id): Path<String>,
    Json(body): Json<PasskeyNameRequest>,
) -> Response
where
    Auth: RoxAuthorizationService,
{
    let caller = match authorize_account_holder(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return err.into_response(),
    };

    let passkey_id = match Uuid::parse_str(raw_id.trim()) {
        Ok(id) => id,
        Err(_) => {
            return CabinetError::bad_request("invalid_passkey_id", "invalid passkey identifier")
                .into_response();
        }
    };

    let trimmed_name = body.name.trim();
    if trimmed_name.is_empty() || trimmed_name.chars().count() > MAX_PASSKEY_NAME_CHARS {
        return CabinetError::bad_request(
            "invalid_passkey_name",
            format!("passkey name must be between 1 and {MAX_PASSKEY_NAME_CHARS} characters"),
        )
        .into_response();
    }

    match sqlx::query(
        r#"
        UPDATE webauthn_credentials
        SET label = $1
        WHERE id = $2
          AND account_id = $3
          AND revoked_at IS NULL
        "#,
    )
    .bind(trimmed_name)
    .bind(passkey_id)
    .bind(caller.account_id)
    .execute(&state.db)
    .await
    {
        Ok(done) if done.rows_affected() > 0 => StatusCode::NO_CONTENT.into_response(),
        Ok(_) => CabinetError::not_found("passkey_not_found", "passkey not found").into_response(),
        Err(err) => CabinetError::internal("failed to rename passkey", err).into_response(),
    }
}

async fn revoke_passkey<Auth>(
    State(state): State<AccountCabinetState<Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path(raw_id): Path<String>,
) -> Response
where
    Auth: RoxAuthorizationService,
{
    let caller = match authorize_account_holder(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return err.into_response(),
    };

    let passkey_id = match Uuid::parse_str(raw_id.trim()) {
        Ok(id) => id,
        Err(_) => {
            return CabinetError::bad_request("invalid_passkey_id", "invalid passkey identifier")
                .into_response();
        }
    };

    match webauthn::revoke_credential(&state.db, caller.account_id, passkey_id).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(WebAuthnError::CredentialNotFound) => {
            CabinetError::not_found("passkey_not_found", "passkey not found").into_response()
        }
        Err(WebAuthnError::CannotRevokeLastCredential) => CabinetError::conflict(
            "last_passkey_protected",
            "cannot revoke the last active passkey on your account",
        )
        .into_response(),
        Err(err) => CabinetError::internal("failed to revoke passkey", err).into_response(),
    }
}

async fn revoke_session<Auth>(
    State(state): State<AccountCabinetState<Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path(session_id): Path<String>,
) -> Response
where
    Auth: RoxAuthorizationService,
{
    let caller = match authorize_account_holder(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return err.into_response(),
    };

    let trimmed = session_id.trim();
    if trimmed == CURRENT_SESSION_ID {
        return CabinetError::conflict(
            "cannot_revoke_current_session",
            "sign out via /logout to end the current session",
        )
        .into_response();
    }

    let rows = match sqlx::query(
        r#"
        SELECT token_hash
        FROM rox_registration_sessions
        WHERE account_id = $1
          AND consumed_at IS NULL
          AND expires_at > NOW()
        "#,
    )
    .bind(caller.account_id)
    .fetch_all(&state.db)
    .await
    {
        Ok(rows) => rows,
        Err(err) => {
            return CabinetError::internal("failed to query registration sessions", err)
                .into_response();
        }
    };

    let matching_hash = rows.into_iter().find_map(|row| {
        let token_hash: Vec<u8> = row.try_get("token_hash").ok()?;
        (opaque_registration_session_id(&token_hash) == trimmed).then_some(token_hash)
    });

    let Some(token_hash) = matching_hash else {
        return CabinetError::not_found("session_not_found", "session not found").into_response();
    };

    match sqlx::query(
        r#"
        UPDATE rox_registration_sessions
        SET consumed_at = NOW()
        WHERE account_id = $1
          AND token_hash = $2
          AND consumed_at IS NULL
        "#,
    )
    .bind(caller.account_id)
    .bind(token_hash)
    .execute(&state.db)
    .await
    {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => CabinetError::internal("failed to revoke session", err).into_response(),
    }
}

async fn revoke_other_sessions<Auth>(
    State(state): State<AccountCabinetState<Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
) -> Response
where
    Auth: RoxAuthorizationService,
{
    let caller = match authorize_account_holder(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return err.into_response(),
    };

    let mut tx = match state.db.begin().await {
        Ok(tx) => tx,
        Err(err) => return CabinetError::internal("failed to begin tx", err).into_response(),
    };

    if let Err(err) = sqlx::query(
        r#"
        UPDATE rox_registration_sessions
        SET consumed_at = NOW()
        WHERE account_id = $1
          AND consumed_at IS NULL
        "#,
    )
    .bind(caller.account_id)
    .execute(&mut *tx)
    .await
    {
        return CabinetError::internal("failed to revoke registration sessions", err)
            .into_response();
    }

    if let Err(err) = sqlx::query(
        r#"
        UPDATE webauthn_challenges
        SET consumed_at = NOW()
        WHERE account_id = $1
          AND consumed_at IS NULL
        "#,
    )
    .bind(caller.account_id)
    .execute(&mut *tx)
    .await
    {
        return CabinetError::internal("failed to invalidate pending challenges", err)
            .into_response();
    }

    if let Err(err) = tx.commit().await {
        return CabinetError::internal("failed to commit session revocation", err).into_response();
    }

    StatusCode::NO_CONTENT.into_response()
}

// ============================================================================
// 4. Rox Mail
// ============================================================================

async fn get_mail<Auth>(
    State(state): State<AccountCabinetState<Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
) -> Response
where
    Auth: RoxAuthorizationService,
{
    let caller = match authorize_account_holder(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return err.into_response(),
    };

    match load_mail_snapshot(&state.db, &caller).await {
        Ok(snapshot) => json_no_store(StatusCode::OK, snapshot),
        Err(err) => err.into_response(),
    }
}

async fn put_primary_sender<Auth>(
    State(state): State<AccountCabinetState<Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Json(body): Json<SetPrimarySenderRequest>,
) -> Response
where
    Auth: RoxAuthorizationService,
{
    let caller = match authorize_account_holder(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return err.into_response(),
    };

    let requested = body.address.trim().to_ascii_lowercase();
    if requested.is_empty() || !requested.contains('@') {
        return CabinetError::bad_request("invalid_sender_address", "valid email address required")
            .into_response();
    }

    let handle = match load_account_handle(&state.db, caller.account_id).await {
        Ok(h) => h,
        Err(err) => return err.into_response(),
    };
    let rox_address = if handle.is_empty() {
        String::new()
    } else {
        format!("{handle}@rox.one")
    };

    let matching_link_id = match sqlx::query_scalar::<_, Uuid>(
        r#"
        SELECT id
        FROM email_links
        WHERE rox_id = $1
          AND LOWER(email_address::text) = $2
          AND deleting_at IS NULL
          AND disconnect_requested_at IS NULL
        LIMIT 1
        "#,
    )
    .bind(&caller.user_id)
    .bind(&requested)
    .fetch_optional(&state.db)
    .await
    {
        Ok(id) => id,
        Err(err) => {
            return CabinetError::internal("failed to verify sender ownership", err)
                .into_response();
        }
    };

    let owns_rox_address = !rox_address.is_empty() && requested == rox_address;
    if !owns_rox_address && matching_link_id.is_none() {
        return CabinetError::forbidden(
            "sender_not_owned",
            "you can only set an owned @rox.one address or connected inbox as primary sender",
        )
        .into_response();
    }

    let mut tx = match state.db.begin().await {
        Ok(tx) => tx,
        Err(err) => return CabinetError::internal("failed to begin tx", err).into_response(),
    };

    if let Some(link_id) = matching_link_id {
        if let Err(err) = sqlx::query(
            r#"
            UPDATE email_links
            SET is_primary = TRUE,
                updated_at = NOW()
            WHERE id = $1
              AND rox_id = $2
            "#,
        )
        .bind(link_id)
        .bind(&caller.user_id)
        .execute(&mut *tx)
        .await
        {
            return CabinetError::internal("failed to set primary sender", err).into_response();
        }
    } else {
        // Switching primary back to caller's @rox.one handle when no ROX email_links row exists.
        if let Err(err) = sqlx::query(
            r#"
            UPDATE email_links
            SET is_primary = FALSE,
                updated_at = NOW()
            WHERE rox_id = $1
              AND is_primary = TRUE
            "#,
        )
        .bind(&caller.user_id)
        .execute(&mut *tx)
        .await
        {
            return CabinetError::internal("failed to clear external primary sender", err)
                .into_response();
        }
    }

    if let Err(err) = tx.commit().await {
        return CabinetError::internal("failed to commit primary sender", err).into_response();
    }

    match load_mail_snapshot(&state.db, &caller).await {
        Ok(snapshot) => json_no_store(StatusCode::OK, snapshot),
        Err(err) => err.into_response(),
    }
}

async fn retry_mail<Auth>(
    State(state): State<AccountCabinetState<Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
) -> Response
where
    Auth: RoxAuthorizationService,
{
    let caller = match authorize_account_holder(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return err.into_response(),
    };

    if let Err(err) = ensure_account_retryable(&state.db, caller.account_id).await {
        return err.into_response();
    }

    let dry_run = state.is_diagnostic_dry_run();
    if !dry_run {
        let mut tx = match state.db.begin().await {
            Ok(tx) => tx,
            Err(err) => return CabinetError::internal("failed to begin tx", err).into_response(),
        };

        if let Err(err) = sqlx::query(
            r#"
            UPDATE provisioning_operations
            SET state = 'pending',
                next_retry_at = NULL,
                lease_until = NULL,
                error_code = NULL,
                updated_at = NOW()
            WHERE owner_kind = 'account'
              AND owner_id = $1
              AND resource_kind = 'mailbox'
              AND state IN ('retryable', 'blocked', 'unknown')
            "#,
        )
        .bind(caller.account_id)
        .execute(&mut *tx)
        .await
        {
            return CabinetError::internal("failed to retry mailbox provisioning", err)
                .into_response();
        }

        if let Err(err) = sqlx::query(
            r#"
            UPDATE rox_mailboxes
            SET state = 'reserved',
                updated_at = NOW()
            WHERE account_id = $1
              AND state IN ('needs_setup', 'blocked')
            "#,
        )
        .bind(caller.account_id)
        .execute(&mut *tx)
        .await
        {
            return CabinetError::internal("failed to reset mailbox state", err).into_response();
        }

        if let Err(err) = tx.commit().await {
            return CabinetError::internal("failed to commit mail retry", err).into_response();
        }
    }

    match load_mail_snapshot(&state.db, &caller).await {
        Ok(snapshot) => {
            let mut resp = json_no_store(StatusCode::OK, snapshot);
            if dry_run {
                resp.headers_mut()
                    .insert(DIAGNOSTIC_DRY_RUN_HEADER, HeaderValue::from_static("true"));
            }
            resp
        }
        Err(err) => err.into_response(),
    }
}

async fn load_mail_snapshot(
    db: &PgPool,
    caller: &AuthenticatedAccount,
) -> Result<RoxMailSnapshot, CabinetError> {
    let handle = load_account_handle(db, caller.account_id).await?;
    let rox_address = if handle.is_empty() {
        String::new()
    } else {
        format!("{handle}@rox.one")
    };

    let mailbox_row = sqlx::query(
        "SELECT state, inbound_ready, outbound_ready FROM rox_mailboxes WHERE account_id = $1",
    )
    .bind(caller.account_id)
    .fetch_optional(db)
    .await
    .map_err(|err| CabinetError::internal("failed to load rox_mailboxes", err))?;

    let op_row = sqlx::query(
        r#"
        SELECT operation_id, state
        FROM provisioning_operations
        WHERE owner_kind = 'account'
          AND owner_id = $1
          AND resource_kind = 'mailbox'
        ORDER BY slot ASC
        LIMIT 1
        "#,
    )
    .bind(caller.account_id)
    .fetch_optional(db)
    .await
    .map_err(|err| CabinetError::internal("failed to load mailbox provisioning op", err))?;

    let (op_id, op_state): (Option<Uuid>, Option<String>) = match op_row {
        Some(row) => (row.try_get("operation_id").ok(), row.try_get("state").ok()),
        None => (None, None),
    };

    let (inbound_status, outbound_status, forwarding_only, mailbox_blocked) = match mailbox_row {
        Some(row) => {
            let state: String = row.try_get("state").unwrap_or_default();
            let inbound_ready: bool = row.try_get("inbound_ready").unwrap_or(false);
            let outbound_ready: bool = row.try_get("outbound_ready").unwrap_or(false);
            let inbound =
                if inbound_ready || matches!(state.as_str(), "inbound_ready" | "outbound_ready") {
                    MailInboundStatus::Working
                } else if state == "reserved" {
                    MailInboundStatus::Reserved
                } else {
                    MailInboundStatus::SetupRequired
                };
            let outbound = if outbound_ready || state == "outbound_ready" {
                MailOutboundStatus::Working
            } else if matches!(state.as_str(), "inbound_ready" | "reserved") {
                MailOutboundStatus::Configuring
            } else {
                MailOutboundStatus::SetupRequired
            };
            (
                inbound,
                outbound,
                inbound_ready && !outbound_ready,
                state == "blocked",
            )
        }
        None => match op_state.as_deref() {
            Some("ready") => (
                MailInboundStatus::Working,
                MailOutboundStatus::Working,
                false,
                false,
            ),
            Some("pending" | "processing" | "retryable") => (
                MailInboundStatus::Reserved,
                MailOutboundStatus::Configuring,
                false,
                false,
            ),
            Some("blocked" | "unknown" | "revoked") => (
                MailInboundStatus::SetupRequired,
                MailOutboundStatus::SetupRequired,
                false,
                true,
            ),
            _ if !handle.is_empty() => (
                MailInboundStatus::Reserved,
                MailOutboundStatus::Configuring,
                false,
                false,
            ),
            _ => (
                MailInboundStatus::SetupRequired,
                MailOutboundStatus::SetupRequired,
                false,
                false,
            ),
        },
    };

    let error_reference_code = if mailbox_blocked
        || matches!(
            op_state.as_deref(),
            Some("retryable" | "blocked" | "unknown")
        ) {
        Some(match op_id {
            Some(id) => format!(
                "MAIL-{}",
                &id.simple().to_string()[..8].to_ascii_uppercase()
            ),
            None => "MAIL-SETUP".to_owned(),
        })
    } else {
        None
    };

    let link_rows = sqlx::query(
        r#"
        SELECT id, email_address::text AS email_address, provider::text AS provider,
               is_primary, needs_reauth, last_sync_error_at, is_sync_active
        FROM email_links
        WHERE rox_id = $1
          AND deleting_at IS NULL
          AND disconnect_requested_at IS NULL
        ORDER BY is_primary DESC, created_at ASC
        "#,
    )
    .bind(&caller.user_id)
    .fetch_all(db)
    .await
    .map_err(|err| CabinetError::internal("failed to load email links", err))?;

    let mut primary_sender_from_links: Option<String> = None;
    let mut external_inboxes = Vec::new();

    for row in link_rows {
        let Ok(id) = row.try_get::<Uuid, _>("id") else {
            continue;
        };
        let Ok(address) = row.try_get::<String, _>("email_address") else {
            continue;
        };
        let Ok(provider) = row.try_get::<String, _>("provider") else {
            continue;
        };
        let is_primary: bool = row.try_get("is_primary").unwrap_or(false);
        let needs_reauth: bool = row.try_get("needs_reauth").unwrap_or(false);
        let last_sync_error_at: Option<DateTime<Utc>> =
            row.try_get("last_sync_error_at").unwrap_or(None);
        let is_sync_active: bool = row.try_get("is_sync_active").unwrap_or(true);

        if is_primary && primary_sender_from_links.is_none() {
            primary_sender_from_links = Some(address.clone());
        }

        if matches!(provider.as_str(), "GMAIL" | "OUTLOOK") {
            let status = if needs_reauth {
                "needs_reauth"
            } else if last_sync_error_at.is_some() || !is_sync_active {
                "error"
            } else {
                "connected"
            };
            external_inboxes.push(ExternalInboxItem {
                id: id.to_string(),
                provider,
                address,
                status: status.to_owned(),
            });
        }
    }

    let primary_sender = primary_sender_from_links
        .or_else(|| (!rox_address.is_empty()).then(|| rox_address.clone()))
        .or_else(|| external_inboxes.first().map(|item| item.address.clone()))
        .unwrap_or_default();

    Ok(RoxMailSnapshot {
        account_id: caller.account_id.to_string(),
        rox_address,
        inbound_status,
        outbound_status,
        forwarding_only,
        external_inboxes,
        primary_sender,
        error_reference_code,
    })
}

// ============================================================================
// 5. Storage & Contributions
// ============================================================================

async fn get_storage<Auth>(
    State(state): State<AccountCabinetState<Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
) -> Response
where
    Auth: RoxAuthorizationService,
{
    let caller = match authorize_account_holder(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return err.into_response(),
    };

    match load_storage_snapshot(&state.db, &caller, None).await {
        Ok(snapshot) => json_no_store(StatusCode::OK, snapshot),
        Err(err) => err.into_response(),
    }
}

async fn put_storage_contribution<Auth>(
    State(state): State<AccountCabinetState<Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Json(body): Json<UpdateStorageContributionRequest>,
) -> Response
where
    Auth: RoxAuthorizationService,
{
    let caller = match authorize_account_holder(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return err.into_response(),
    };

    if body.consented_cap_bytes < 0 || body.consented_cap_bytes > PERSONAL_QUOTA_BYTES {
        return CabinetError::bad_request(
            "invalid_contribution_cap",
            format!("consented_cap_bytes must be between 0 and {PERSONAL_QUOTA_BYTES}"),
        )
        .into_response();
    }

    let target_team_id = if let Some(raw_team_id) = body.team_id.as_deref() {
        let parsed = match Uuid::parse_str(raw_team_id.trim()) {
            Ok(id) => id,
            Err(_) => {
                return CabinetError::bad_request("invalid_team_id", "invalid team_id")
                    .into_response();
            }
        };
        match resolve_caller_team_role(&state.db, &caller, parsed).await {
            Ok(Some(_)) => parsed,
            Ok(None) => {
                return CabinetError::forbidden(
                    "not_team_member",
                    "cannot contribute storage to a team you do not belong to",
                )
                .into_response();
            }
            Err(err) => return err.into_response(),
        }
    } else {
        match resolve_caller_active_team_id(&state.db, &caller).await {
            Ok(Some(id)) => id,
            Ok(None) => {
                return CabinetError::bad_request(
                    "team_required",
                    "join or create a team before updating shared storage contribution",
                )
                .into_response();
            }
            Err(err) => return err.into_response(),
        }
    };

    let quota_store = PgStorageQuotaStore::new(state.db.clone());
    if let Err(err) = quota_store.ensure_account(caller.account_id).await {
        return map_storage_quota_error(err).into_response();
    }
    if let Err(err) = quota_store.ensure_team(target_team_id).await {
        return map_storage_quota_error(err).into_response();
    }
    if let Err(err) = quota_store
        .set_contribution(caller.account_id, target_team_id, body.consented_cap_bytes)
        .await
    {
        return map_storage_quota_error(err).into_response();
    }

    match load_storage_snapshot(&state.db, &caller, None).await {
        Ok(snapshot) => json_no_store(StatusCode::OK, snapshot),
        Err(err) => err.into_response(),
    }
}

async fn delete_storage_trash<Auth>(
    State(state): State<AccountCabinetState<Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
) -> Response
where
    Auth: RoxAuthorizationService,
{
    let caller = match authorize_account_holder(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return err.into_response(),
    };

    let mut tx = match state.db.begin().await {
        Ok(tx) => tx,
        Err(err) => return CabinetError::internal("failed to begin tx", err).into_response(),
    };

    let freed_trash_bytes: i64 = match sqlx::query_scalar(
        r#"
        WITH deleted AS (
            DELETE FROM storage_object_providers
            WHERE owner_kind = 'account'
              AND owner_id = $1
              AND object_id LIKE 'trash/%'
            RETURNING size_bytes
        )
        SELECT COALESCE(SUM(size_bytes), 0)::bigint FROM deleted
        "#,
    )
    .bind(caller.account_id)
    .fetch_one(&mut *tx)
    .await
    {
        Ok(bytes) => bytes,
        Err(err) => {
            return CabinetError::internal("failed to purge trash objects", err).into_response();
        }
    };

    let expired_reserved_bytes: i64 = match sqlx::query_scalar(
        r#"
        WITH expired AS (
            UPDATE storage_reservations
            SET state = 'expired',
                updated_at = NOW()
            WHERE owner_kind = 'account'
              AND owner_id = $1
              AND state = 'reserved'
              AND expires_at <= NOW()
            RETURNING reserved_bytes
        )
        SELECT COALESCE(SUM(reserved_bytes), 0)::bigint FROM expired
        "#,
    )
    .bind(caller.account_id)
    .fetch_one(&mut *tx)
    .await
    {
        Ok(bytes) => bytes,
        Err(err) => {
            return CabinetError::internal("failed to expire stale reservations", err)
                .into_response();
        }
    };

    if freed_trash_bytes > 0 || expired_reserved_bytes > 0 {
        if let Err(err) = sqlx::query(
            r#"
            UPDATE storage_accounts
            SET used_bytes = GREATEST(0, used_bytes - $2),
                reserved_bytes = GREATEST(0, reserved_bytes - $3),
                version = version + 1,
                updated_at = NOW()
            WHERE owner_kind = 'account'
              AND owner_id = $1
            "#,
        )
        .bind(caller.account_id)
        .bind(freed_trash_bytes)
        .bind(expired_reserved_bytes)
        .execute(&mut *tx)
        .await
        {
            return CabinetError::internal("failed to update storage account counters", err)
                .into_response();
        }
    }

    if let Err(err) = tx.commit().await {
        return CabinetError::internal("failed to commit trash purge", err).into_response();
    }

    match load_storage_snapshot(&state.db, &caller, None).await {
        Ok(snapshot) => json_no_store(StatusCode::OK, snapshot),
        Err(err) => err.into_response(),
    }
}

fn map_storage_quota_error(err: StorageQuotaError) -> CabinetError {
    match err {
        StorageQuotaError::AlreadyFundingAnotherTeam { .. } => CabinetError::conflict(
            "already_funding_another_team",
            "each account can contribute unused storage to at most one team",
        ),
        StorageQuotaError::InvalidContributionCap { .. }
        | StorageQuotaError::InvalidByteCount(_) => {
            CabinetError::bad_request("invalid_contribution_cap", err.to_string())
        }
        other => CabinetError::internal("storage quota operation failed", other),
    }
}

async fn load_storage_snapshot(
    db: &PgPool,
    caller: &AuthenticatedAccount,
    known_plan_tier: Option<&str>,
) -> Result<StoragePersonalSnapshot, CabinetError> {
    raise_personal_quota_to_plan(db, caller.account_id)
        .await
        .map_err(|err| CabinetError::internal("failed to apply the plan's storage", err))?;
    let storage_row = sqlx::query(
        r#"
        SELECT quota_bytes, used_bytes, reserved_bytes
        FROM storage_accounts
        WHERE owner_kind = 'account'
          AND owner_id = $1
        "#,
    )
    .bind(caller.account_id)
    .fetch_optional(db)
    .await
    .map_err(|err| CabinetError::internal("failed to load personal storage", err))?;

    let (quota_bytes, used_personal_bytes, upload_reserve_bytes) = match storage_row {
        Some(row) => (
            row.try_get::<i64, _>("quota_bytes")
                .unwrap_or(PERSONAL_QUOTA_BYTES),
            row.try_get::<i64, _>("used_bytes").unwrap_or(0),
            row.try_get::<i64, _>("reserved_bytes").unwrap_or(0),
        ),
        None => (PERSONAL_QUOTA_BYTES, 0, 0),
    };

    let contrib_row = sqlx::query(
        r#"
        SELECT team_id, consented_cap_bytes, allocated_bytes
        FROM team_storage_contributions
        WHERE account_id = $1
        "#,
    )
    .bind(caller.account_id)
    .fetch_optional(db)
    .await
    .map_err(|err| CabinetError::internal("failed to load team storage contribution", err))?;

    let (contrib_team_id, consented_cap_bytes, team_used_from_my_share_bytes) = match contrib_row {
        Some(row) => (
            row.try_get::<Uuid, _>("team_id").ok(),
            row.try_get::<i64, _>("consented_cap_bytes").unwrap_or(0),
            row.try_get::<i64, _>("allocated_bytes").unwrap_or(0),
        ),
        None => (None, 0, 0),
    };

    let active_team_id = match contrib_team_id {
        Some(id) => Some(id),
        None => resolve_caller_active_team_id(db, caller).await?,
    };

    let (team_base_quota_bytes, team_other_members_contribution_bytes, team_current_used_bytes) =
        if let Some(team_id) = active_team_id {
            let team_sa = sqlx::query(
                r#"
                SELECT quota_bytes, used_bytes
                FROM storage_accounts
                WHERE owner_kind = 'team'
                  AND owner_id = $1
                "#,
            )
            .bind(team_id)
            .fetch_optional(db)
            .await
            .map_err(|err| CabinetError::internal("failed to load team storage", err))?;

            let (base_quota, team_used) = match team_sa {
                Some(row) => (
                    row.try_get::<i64, _>("quota_bytes")
                        .unwrap_or(TEAM_BASE_QUOTA_BYTES),
                    row.try_get::<i64, _>("used_bytes").unwrap_or(0),
                ),
                None => (TEAM_BASE_QUOTA_BYTES, 0),
            };

            let other_contrib: i64 = sqlx::query_scalar(
                r#"
                SELECT COALESCE(SUM(
                    LEAST(
                        c.consented_cap_bytes,
                        GREATEST(
                            0,
                            COALESCE(sa.quota_bytes, $3) - COALESCE(sa.used_bytes, 0) - COALESCE(sa.reserved_bytes, 0)
                        )
                    )
                ), 0)::bigint
                FROM team_storage_contributions c
                LEFT JOIN storage_accounts sa
                  ON sa.owner_kind = 'account' AND sa.owner_id = c.account_id
                WHERE c.team_id = $1
                  AND c.account_id <> $2
                "#,
            )
            .bind(team_id)
            .bind(caller.account_id)
            .bind(PERSONAL_QUOTA_BYTES)
            .fetch_one(db)
            .await
            .map_err(|err| CabinetError::internal("failed to sum teammate contributions", err))?;

            (base_quota, other_contrib, team_used)
        } else {
            (TEAM_BASE_QUOTA_BYTES, 0, 0)
        };

    let trash_row = sqlx::query(
        r#"
        SELECT COUNT(*)::bigint AS trash_count,
               COALESCE(SUM(size_bytes), 0)::bigint AS trash_bytes
        FROM storage_object_providers
        WHERE owner_kind = 'account'
          AND owner_id = $1
          AND object_id LIKE 'trash/%'
        "#,
    )
    .bind(caller.account_id)
    .fetch_one(db)
    .await
    .map_err(|err| CabinetError::internal("failed to load trash stats", err))?;

    let trash_items_count: i64 = trash_row.try_get("trash_count").unwrap_or(0);
    let trash_bytes: i64 = trash_row.try_get("trash_bytes").unwrap_or(0);

    let large_rows = sqlx::query(
        r#"
        SELECT object_id, size_bytes, created_at
        FROM storage_object_providers
        WHERE owner_kind = 'account'
          AND owner_id = $1
          AND object_id NOT LIKE 'trash/%'
        ORDER BY size_bytes DESC, created_at DESC
        LIMIT 10
        "#,
    )
    .bind(caller.account_id)
    .fetch_all(db)
    .await
    .map_err(|err| CabinetError::internal("failed to load large files", err))?;

    let large_files = large_rows
        .into_iter()
        .filter_map(|row| {
            let id: String = row.try_get("object_id").ok()?;
            let size_bytes: i64 = row.try_get("size_bytes").ok()?;
            let created_at: DateTime<Utc> = row.try_get("created_at").ok()?;
            let name = id.rsplit('/').next().unwrap_or(&id).to_owned();
            Some(LargeFileItem {
                id,
                name,
                size_bytes,
                updated_at: created_at.to_rfc3339(),
            })
        })
        .collect();

    let plan_is_pilot = match known_plan_tier {
        Some(tier) => tier == "rox_pilot",
        None => sqlx::query_scalar!(
            r#"SELECT plan_tier AS "plan_tier!" FROM owner_effective_entitlement($1, now())"#,
            caller.account_id,
        )
        .fetch_optional(db)
        .await
        .map_err(|err| CabinetError::internal("failed to read plan_tier", err))?
        .is_some_and(|tier| tier == "rox_pilot"),
    };

    let has_physical_pool =
        sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM physical_pool_state)")
            .fetch_one(db)
            .await
            .unwrap_or(false);

    let free_bytes = quota_bytes
        .saturating_sub(used_personal_bytes)
        .saturating_sub(upload_reserve_bytes)
        .saturating_sub(team_used_from_my_share_bytes)
        .max(0);

    Ok(StoragePersonalSnapshot {
        quota_bytes,
        used_personal_bytes,
        trash_bytes,
        upload_reserve_bytes,
        team_used_from_my_share_bytes,
        free_bytes,
        pilot_pool_note: plan_is_pilot || has_physical_pool,
        consented_cap_bytes,
        team_base_quota_bytes,
        team_other_members_contribution_bytes,
        team_current_used_bytes,
        large_files,
        trash_items_count,
    })
}

// ============================================================================
// 6. Team Workspace, Creation, Join & Join Applications
// ============================================================================

async fn resolve_caller_active_team_id(
    db: &PgPool,
    caller: &AuthenticatedAccount,
) -> Result<Option<Uuid>, CabinetError> {
    sqlx::query_scalar::<_, Uuid>(
        r#"
        SELECT tu.team_id
        FROM team_user tu
        WHERE tu.user_id = $1
           OR tu.user_id IN (
               SELECT user_profile_id
               FROM account_user_links
               WHERE account_id = $2
                 AND user_profile_id IS NOT NULL
           )
        LIMIT 1
        "#,
    )
    .bind(&caller.user_id)
    .bind(caller.account_id)
    .fetch_optional(db)
    .await
    .map_err(|err| CabinetError::internal("failed to resolve active team", err))
}

async fn resolve_caller_team_role<'e>(
    db: impl sqlx::PgExecutor<'e>,
    caller: &AuthenticatedAccount,
    team_id: Uuid,
) -> Result<Option<TeamViewerRole>, CabinetError> {
    let raw_role = sqlx::query_scalar::<_, String>(
        r#"
        SELECT tu.team_role::text
        FROM team_user tu
        WHERE tu.team_id = $1
          AND (
              tu.user_id = $2
              OR tu.user_id IN (
                  SELECT user_profile_id
                  FROM account_user_links
                  WHERE account_id = $3
                    AND user_profile_id IS NOT NULL
              )
          )
        LIMIT 1
        "#,
    )
    .bind(team_id)
    .bind(&caller.user_id)
    .bind(caller.account_id)
    .fetch_optional(db)
    .await
    .map_err(|err| CabinetError::internal("failed to verify team membership", err))?;

    Ok(raw_role.as_deref().and_then(TeamViewerRole::parse))
}

async fn get_team_workspace<Auth>(
    State(state): State<AccountCabinetState<Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path(raw_team_id): Path<String>,
) -> Response
where
    Auth: RoxAuthorizationService,
{
    let caller = match authorize_account_holder(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return err.into_response(),
    };

    let team_id = match Uuid::parse_str(raw_team_id.trim()) {
        Ok(id) => id,
        Err(_) => {
            return CabinetError::bad_request("invalid_team_id", "invalid team identifier")
                .into_response();
        }
    };

    let viewer_role = match resolve_caller_team_role(&state.db, &caller, team_id).await {
        Ok(Some(role)) => role,
        Ok(None) => {
            return CabinetError::forbidden("not_team_member", "you are not a member of this team")
                .into_response();
        }
        Err(err) => return err.into_response(),
    };

    match load_team_workspace_snapshot(
        &state.db,
        state.invite_keyring.as_ref(),
        team_id,
        viewer_role,
    )
    .await
    {
        Ok(snapshot) => json_no_store(StatusCode::OK, snapshot),
        Err(err) => err.into_response(),
    }
}

async fn create_team<Auth>(
    State(state): State<AccountCabinetState<Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Json(body): Json<CreateTeamRequest>,
) -> Response
where
    Auth: RoxAuthorizationService,
{
    let caller = match authorize_account_holder(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return err.into_response(),
    };

    let team_name = body.name.trim();
    if team_name.is_empty() || team_name.chars().count() > MAX_TEAM_NAME_CHARS {
        return CabinetError::bad_request(
            "invalid_team_name",
            format!("team name must be between 1 and {MAX_TEAM_NAME_CHARS} characters"),
        )
        .into_response();
    }

    let handle = match MailboxHandle::parse_normalized(&body.handle) {
        Ok(h) => h,
        Err(_) => {
            return CabinetError::bad_request(
                "invalid_handle",
                "team handle is invalid or reserved",
            )
            .into_response();
        }
    };

    if let Ok(Some(_)) = resolve_caller_active_team_id(&state.db, &caller).await {
        return CabinetError::conflict("already_in_team", "you already belong to a team")
            .into_response();
    }

    let owner_user_exists =
        sqlx::query_scalar::<_, bool>(r#"SELECT EXISTS(SELECT 1 FROM "User" WHERE id = $1)"#)
            .bind(&caller.user_id)
            .fetch_one(&state.db)
            .await
            .unwrap_or(false);
    if !owner_user_exists {
        return CabinetError::conflict(
            "user_profile_required",
            "complete account setup before creating a team",
        )
        .into_response();
    }

    let team_id = Uuid::now_v7();
    let team_slug = derive_team_slug(handle.as_str());

    let mut tx = match state.db.begin().await {
        Ok(tx) => tx,
        Err(err) => return CabinetError::internal("failed to begin tx", err).into_response(),
    };

    if let Err(err) = sqlx::query(
        r#"
        INSERT INTO team (id, name, owner_id, slug)
        VALUES ($1, $2, $3, $4)
        "#,
    )
    .bind(team_id)
    .bind(team_name)
    .bind(&caller.user_id)
    .bind(&team_slug)
    .execute(&mut *tx)
    .await
    {
        if let sqlx::Error::Database(ref db_err) = err
            && db_err.is_unique_violation()
        {
            return CabinetError::conflict("already_in_team", "you already own a team")
                .into_response();
        }
        return CabinetError::internal("failed to insert team", err).into_response();
    }

    if let Err(err) = sqlx::query(
        r#"
        INSERT INTO team_user (user_id, team_id, team_role)
        VALUES ($1, $2, 'owner'::team_role)
        "#,
    )
    .bind(&caller.user_id)
    .bind(team_id)
    .execute(&mut *tx)
    .await
    {
        if let sqlx::Error::Database(ref db_err) = err
            && db_err.is_unique_violation()
        {
            return CabinetError::conflict("already_in_team", "you already belong to a team")
                .into_response();
        }
        return CabinetError::internal("failed to insert team owner membership", err)
            .into_response();
    }

    if let Err(err) = claim_handle_for_team_in_tx(&mut tx, team_id, &handle).await {
        return match err {
            HandleError::AlreadyTaken => {
                CabinetError::conflict("handle_taken", "that team handle is already taken")
            }
            HandleError::InvalidOrReserved => CabinetError::bad_request(
                "invalid_handle",
                "that team handle is invalid or reserved",
            ),
            other => CabinetError::internal("failed to claim team handle", other),
        }
        .into_response();
    }

    if let Err(err) = sqlx::query(
        r#"
        INSERT INTO public_profiles (
            owner_kind, owner_id, visibility, display_name, show_rox_email, allow_indexing, dm_policy
        )
        VALUES ('team', $1, 'private', $2, FALSE, FALSE, 'nobody')
        ON CONFLICT (owner_kind, owner_id) DO NOTHING
        "#,
    )
    .bind(team_id)
    .bind(team_name)
    .execute(&mut *tx)
    .await
    {
        return CabinetError::internal("failed to initialize team profile", err).into_response();
    }

    if let Err(err) = sqlx::query(
        r#"
        INSERT INTO storage_accounts (owner_kind, owner_id, quota_bytes)
        VALUES ('team', $1, $2)
        ON CONFLICT (owner_kind, owner_id) DO NOTHING
        "#,
    )
    .bind(team_id)
    .bind(TEAM_BASE_QUOTA_BYTES)
    .execute(&mut *tx)
    .await
    {
        return CabinetError::internal("failed to initialize team storage quota", err)
            .into_response();
    }

    if state.team_invites_v2_allowed() {
        let Some(keyring) = state.invite_keyring.as_ref() else {
            return CabinetError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "invite_keyring_unconfigured",
                "team invite link service is not configured",
            )
            .into_response();
        };
        let raw_code = InviteLinkV2Keyring::generate_code();
        let token_hmac = keyring.compute_hmac(&raw_code);
        let token_ciphertext = match keyring.encrypt_code(team_id, 1, &raw_code) {
            Ok(ct) => ct,
            Err(err) => {
                return CabinetError::internal("failed to encrypt invite link", err)
                    .into_response();
            }
        };

        if let Err(err) = sqlx::query(
            r#"
            INSERT INTO team_invite_links_v2 (
                id, team_id, generation, token_hmac, token_ciphertext, created_by
            )
            VALUES ($1, $2, 1, $3, $4, $5)
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(team_id)
        .bind(token_hmac.as_slice())
        .bind(token_ciphertext.as_slice())
        .bind(caller.account_id)
        .execute(&mut *tx)
        .await
        {
            return CabinetError::internal("failed to create initial invite link", err)
                .into_response();
        }
    }

    if let Err(err) =
        record_team_created_outbox_in_tx(&mut tx, team_id, handle.as_str(), caller.account_id).await
    {
        return CabinetError::internal("failed to record team creation outbox", err)
            .into_response();
    }

    if let Err(err) = tx.commit().await {
        return CabinetError::internal("failed to commit team creation", err).into_response();
    }

    match load_team_workspace_snapshot(
        &state.db,
        state.invite_keyring.as_ref(),
        team_id,
        TeamViewerRole::Owner,
    )
    .await
    {
        Ok(snapshot) => json_no_store(StatusCode::CREATED, snapshot),
        Err(err) => err.into_response(),
    }
}

fn derive_team_slug(handle: &str) -> String {
    let mut slug = String::new();
    let mut prev_underscore = true;
    for ch in handle.chars() {
        if ch.is_ascii_alphabetic() {
            slug.push(ch.to_ascii_uppercase());
            prev_underscore = false;
        } else if !prev_underscore {
            slug.push('_');
            prev_underscore = true;
        }
    }
    while slug.ends_with('_') {
        slug.pop();
    }
    if slug.len() > 20 {
        slug.truncate(20);
        while slug.ends_with('_') {
            slug.pop();
        }
    }
    if slug.is_empty() {
        "ROX".to_owned()
    } else {
        slug
    }
}

fn extract_invite_code(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some((_, code)) = trimmed.rsplit_once("/join/") {
        let cleaned = code.split(['?', '#']).next().unwrap_or(code).trim();
        if !cleaned.is_empty() {
            return cleaned;
        }
    }
    trimmed
}

async fn join_team<Auth>(
    State(state): State<AccountCabinetState<Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Json(body): Json<JoinTeamRequest>,
) -> Response
where
    Auth: RoxAuthorizationService,
{
    let caller = match authorize_account_holder(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return err.into_response(),
    };

    let code = extract_invite_code(&body.invite);
    if code.is_empty() {
        return CabinetError::bad_request("invalid_invite", "invite code or link is required")
            .into_response();
    }

    if let Ok(Some(_)) = resolve_caller_active_team_id(&state.db, &caller).await {
        return CabinetError::conflict("already_in_team", "you already belong to a team")
            .into_response();
    }

    let mut tx = match state.db.begin().await {
        Ok(tx) => tx,
        Err(err) => return CabinetError::internal("failed to begin tx", err).into_response(),
    };

    let v2_row = if let Some(keyring) = state.invite_keyring.as_ref() {
        let token_hmac = keyring.compute_hmac(code);
        match sqlx::query(
            r#"
            SELECT id, team_id, max_uses, uses_count, expires_at
            FROM team_invite_links_v2
            WHERE token_hmac = $1
              AND revoked_at IS NULL
            FOR UPDATE
            "#,
        )
        .bind(token_hmac.as_slice())
        .fetch_optional(&mut *tx)
        .await
        {
            Ok(row) => row,
            Err(err) => {
                return CabinetError::internal("failed to query v2 invite link", err)
                    .into_response();
            }
        }
    } else {
        None
    };

    let team_id = if let Some(row) = v2_row {
        let invite_id: Uuid = match row.try_get("id") {
            Ok(v) => v,
            Err(err) => {
                return CabinetError::internal("invalid invite row", err).into_response();
            }
        };
        let team_id: Uuid = match row.try_get("team_id") {
            Ok(v) => v,
            Err(err) => {
                return CabinetError::internal("invalid invite row", err).into_response();
            }
        };
        let max_uses: Option<i32> = row.try_get("max_uses").unwrap_or(None);
        let uses_count: i32 = row.try_get("uses_count").unwrap_or(0);
        let expires_at: Option<DateTime<Utc>> = row.try_get("expires_at").unwrap_or(None);

        if expires_at.is_some_and(|exp| exp <= Utc::now()) {
            return CabinetError::not_found(
                "invite_expired",
                "this invite link has expired or been revoked",
            )
            .into_response();
        }
        if max_uses.is_some_and(|max| uses_count >= max) {
            return CabinetError::conflict(
                "invite_exhausted",
                "this invite link has reached its maximum number of uses",
            )
            .into_response();
        }

        if let Err(err) =
            sqlx::query("UPDATE team_invite_links_v2 SET uses_count = uses_count + 1 WHERE id = $1")
                .bind(invite_id)
                .execute(&mut *tx)
                .await
        {
            return CabinetError::internal("failed to consume invite link", err).into_response();
        }

        team_id
    } else if let Ok(legacy_token) = Uuid::parse_str(code) {
        match sqlx::query_scalar::<_, Uuid>("SELECT team_id FROM team_invite_link WHERE token = $1")
            .bind(legacy_token)
            .fetch_optional(&mut *tx)
            .await
        {
            Ok(Some(team_id)) => team_id,
            Ok(None) => {
                return CabinetError::not_found(
                    "invalid_invite",
                    "invite link is invalid, expired, or revoked",
                )
                .into_response();
            }
            Err(err) => {
                return CabinetError::internal("failed to query legacy invite link", err)
                    .into_response();
            }
        }
    } else {
        return CabinetError::not_found(
            "invalid_invite",
            "invite link is invalid, expired, or revoked",
        )
        .into_response();
    };

    if let Err(err) = sqlx::query(
        r#"
        INSERT INTO team_user (user_id, team_id, team_role)
        VALUES ($1, $2, 'member'::team_role)
        "#,
    )
    .bind(&caller.user_id)
    .bind(team_id)
    .execute(&mut *tx)
    .await
    {
        if let sqlx::Error::Database(ref db_err) = err
            && db_err.is_unique_violation()
        {
            return CabinetError::conflict("already_in_team", "you already belong to a team")
                .into_response();
        }
        return CabinetError::internal("failed to add team membership", err).into_response();
    }

    if let Err(err) = tx.commit().await {
        return CabinetError::internal("failed to commit team join", err).into_response();
    }

    match load_team_workspace_snapshot(
        &state.db,
        state.invite_keyring.as_ref(),
        team_id,
        TeamViewerRole::Member,
    )
    .await
    {
        Ok(snapshot) => json_no_store(StatusCode::OK, snapshot),
        Err(err) => err.into_response(),
    }
}

async fn review_team_application<Auth>(
    State(state): State<AccountCabinetState<Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path((raw_team_id, raw_application_id)): Path<(String, String)>,
    Json(body): Json<ReviewApplicationRequest>,
) -> Response
where
    Auth: RoxAuthorizationService,
{
    let caller = match authorize_account_holder(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return err.into_response(),
    };

    let team_id = match Uuid::parse_str(raw_team_id.trim()) {
        Ok(id) => id,
        Err(_) => {
            return CabinetError::bad_request("invalid_team_id", "invalid team identifier")
                .into_response();
        }
    };
    let application_id = match Uuid::parse_str(raw_application_id.trim()) {
        Ok(id) => id,
        Err(_) => {
            return CabinetError::bad_request(
                "invalid_application_id",
                "invalid application identifier",
            )
            .into_response();
        }
    };

    let admin_required = || {
        CabinetError::forbidden(
            "admin_required",
            "only team owners and admins can review join applications",
        )
        .into_response()
    };
    // Do not let non-members take another team's billing or row lock.
    match resolve_caller_team_role(&state.db, &caller, team_id).await {
        Ok(Some(role)) if role.is_admin() => {}
        Ok(_) => return admin_required(),
        Err(err) => return err.into_response(),
    }

    let mut tx = match state.db.begin().await {
        Ok(tx) => tx,
        Err(err) => return CabinetError::internal("failed to begin tx", err).into_response(),
    };
    if matches!(body.decision, ApplicationDecision::Approve)
        && let Err(err) = owner_membership::lock_billing(&mut tx, team_id).await
    {
        return CabinetError::internal("failed to lock team billing", err).into_response();
    }
    // The owner command locks the parent before any application. Use a fresh
    // statement for authorization after any archive/transfer/role edit commits.
    match sqlx::query_scalar::<_, Uuid>(
        "/* cabinet application review */ SELECT id FROM team WHERE id=$1 AND archived_at IS NULL FOR UPDATE",
    )
    .bind(team_id)
    .fetch_optional(&mut *tx)
    .await
    {
        Ok(Some(_)) => {}
        Ok(None) => {
            return CabinetError::not_found("team_not_found", "team not found").into_response();
        }
        Err(err) => return CabinetError::internal("failed to lock team", err).into_response(),
    }
    let viewer_role = match resolve_caller_team_role(&mut *tx, &caller, team_id).await {
        Ok(Some(role)) if role.is_admin() => role,
        Ok(_) => return admin_required(),
        Err(err) => return err.into_response(),
    };

    let app_row = match sqlx::query(
        r#"
        SELECT account_id, status
        FROM team_join_applications
        WHERE id = $1
          AND team_id = $2
        FOR UPDATE
        "#,
    )
    .bind(application_id)
    .bind(team_id)
    .fetch_optional(&mut *tx)
    .await
    {
        Ok(Some(row)) => row,
        Ok(None) => {
            return CabinetError::not_found("application_not_found", "application not found")
                .into_response();
        }
        Err(err) => {
            return CabinetError::internal("failed to lock application", err).into_response();
        }
    };

    let applicant_account_id: Uuid = match app_row.try_get("account_id") {
        Ok(id) => id,
        Err(err) => return CabinetError::internal("invalid application row", err).into_response(),
    };
    let status: String = match app_row.try_get("status") {
        Ok(s) => s,
        Err(err) => return CabinetError::internal("invalid application row", err).into_response(),
    };

    if status != "pending" {
        return CabinetError::conflict(
            "application_not_pending",
            "application has already been reviewed",
        )
        .into_response();
    }

    match body.decision {
        ApplicationDecision::Approve => {
            match owner_membership::require_local_seats(&mut tx, team_id).await {
                Ok(()) => {}
                Err(ChangeError::Conflict) => {
                    return CabinetError::conflict(
                        "coordinated_billing_required",
                        "team seats must be changed through team billing",
                    )
                    .into_response();
                }
                Err(ChangeError::Database(error)) if owner_membership::lock_busy(&error) => {
                    return CabinetError::conflict("team_busy", "team is being updated")
                        .into_response();
                }
                Err(error) => {
                    return CabinetError::internal("failed to check team billing", error)
                        .into_response();
                }
            }
            let applicant_user_id = match sqlx::query_scalar::<_, String>(
                r#"
                SELECT user_profile_id
                FROM account_user_links
                WHERE account_id = $1
                  AND user_profile_id IS NOT NULL
                ORDER BY is_primary DESC, created_at ASC
                LIMIT 1
                "#,
            )
            .bind(applicant_account_id)
            .fetch_optional(&mut *tx)
            .await
            {
                Ok(Some(uid)) => uid,
                Ok(None) => {
                    return CabinetError::conflict(
                        "applicant_profile_missing",
                        "applicant does not have a linked user profile",
                    )
                    .into_response();
                }
                Err(err) => {
                    return CabinetError::internal("failed to resolve applicant profile", err)
                        .into_response();
                }
            };

            let existing_team: Option<Uuid> = match sqlx::query_scalar(
                "SELECT team_id FROM team_user WHERE user_id = $1 FOR UPDATE",
            )
            .bind(&applicant_user_id)
            .fetch_optional(&mut *tx)
            .await
            {
                Ok(t) => t,
                Err(err) => {
                    return CabinetError::internal("failed to check applicant team", err)
                        .into_response();
                }
            };

            if existing_team.is_some_and(|tid| tid != team_id) {
                return CabinetError::conflict(
                    "applicant_already_in_team",
                    "applicant already belongs to another team",
                )
                .into_response();
            }

            if let Err(err) = sqlx::query(
                r#"
                INSERT INTO team_user (user_id, team_id, team_role)
                VALUES ($1, $2, 'member'::team_role)
                ON CONFLICT (user_id, team_id) DO NOTHING
                "#,
            )
            .bind(&applicant_user_id)
            .bind(team_id)
            .execute(&mut *tx)
            .await
            {
                if err
                    .as_database_error()
                    .is_some_and(|db| db.is_unique_violation())
                {
                    return CabinetError::conflict(
                        "applicant_already_in_team",
                        "applicant already belongs to another team",
                    )
                    .into_response();
                }
                return CabinetError::internal("failed to create member row", err).into_response();
            }

            if let Err(err) = sqlx::query(
                r#"
                UPDATE team_join_applications
                SET status = 'approved',
                    reviewed_by = $2,
                    reviewed_at = NOW()
                WHERE id = $1
                "#,
            )
            .bind(application_id)
            .bind(caller.account_id)
            .execute(&mut *tx)
            .await
            {
                return CabinetError::internal("failed to mark application approved", err)
                    .into_response();
            }
        }
        ApplicationDecision::Reject => {
            if let Err(err) = sqlx::query(
                r#"
                UPDATE team_join_applications
                SET status = 'rejected',
                    reviewed_by = $2,
                    reviewed_at = NOW()
                WHERE id = $1
                "#,
            )
            .bind(application_id)
            .bind(caller.account_id)
            .execute(&mut *tx)
            .await
            {
                return CabinetError::internal("failed to mark application rejected", err)
                    .into_response();
            }
        }
    }

    if let Err(err) = tx.commit().await {
        return CabinetError::internal("failed to commit application decision", err)
            .into_response();
    }

    match load_team_workspace_snapshot(
        &state.db,
        state.invite_keyring.as_ref(),
        team_id,
        viewer_role,
    )
    .await
    {
        Ok(snapshot) => json_no_store(StatusCode::OK, snapshot),
        Err(err) => err.into_response(),
    }
}

async fn load_team_workspace_snapshot(
    db: &PgPool,
    keyring: Option<&InviteLinkV2Keyring>,
    team_id: Uuid,
    viewer_role: TeamViewerRole,
) -> Result<TeamWorkspaceSnapshot, CabinetError> {
    let team_row =
        sqlx::query("SELECT name, slug, allow_non_admin_invites FROM team WHERE id = $1")
            .bind(team_id)
            .fetch_optional(db)
            .await
            .map_err(|err| CabinetError::internal("failed to load team", err))?
            .ok_or_else(|| CabinetError::not_found("team_not_found", "team not found"))?;

    let team_name: String = team_row
        .try_get("name")
        .map_err(|err| CabinetError::internal("invalid team row", err))?;
    let team_slug: String = team_row.try_get("slug").unwrap_or_default();
    let allow_non_admin_invites: bool =
        team_row.try_get("allow_non_admin_invites").unwrap_or(false);

    let handle = sqlx::query_scalar::<_, String>(
        r#"
        SELECT normalized
        FROM handles
        WHERE owner_kind = 'team'
          AND team_id = $1
          AND state = 'active'
        LIMIT 1
        "#,
    )
    .bind(team_id)
    .fetch_optional(db)
    .await
    .map_err(|err| CabinetError::internal("failed to load team handle", err))?
    .unwrap_or_else(|| team_slug.to_ascii_lowercase());

    let visibility = sqlx::query_scalar::<_, String>(
        "SELECT visibility FROM public_profiles WHERE owner_kind = 'team' AND owner_id = $1",
    )
    .bind(team_id)
    .fetch_optional(db)
    .await
    .map_err(|err| CabinetError::internal("failed to load team visibility", err))?
    .map(|v| ProfileVisibility::parse(&v))
    .unwrap_or(ProfileVisibility::Private);

    let channel_rows = sqlx::query(
        r#"
        SELECT id, title, slug
        FROM published_channels
        WHERE owner_kind = 'team'
          AND owner_id = $1
          AND published_at IS NOT NULL
          AND unpublished_at IS NULL
        ORDER BY created_at ASC
        "#,
    )
    .bind(team_id)
    .fetch_all(db)
    .await
    .map_err(|err| CabinetError::internal("failed to load team channels", err))?;

    let published_channels = channel_rows
        .into_iter()
        .filter_map(|row| {
            Some(TeamPublishedChannel {
                id: row.try_get::<Uuid, _>("id").ok()?.to_string(),
                name: row.try_get("title").ok()?,
                slug: row.try_get("slug").ok()?,
            })
        })
        .collect();

    let invite_code = if viewer_role.is_admin() || allow_non_admin_invites {
        load_active_team_invite_code(db, keyring, team_id).await?
    } else {
        String::new()
    };

    // Only owners and admins see pending join applications. Projection strictly excludes
    // external sign-in emails, personal files, and private notes.
    let applications = if viewer_role.is_admin() {
        let app_rows = sqlx::query(
            r#"
            SELECT
                a.id,
                a.note,
                a.created_at,
                COALESCE(h.normalized, '') AS handle,
                COALESCE(NULLIF(BTRIM(pp.display_name), ''), h.normalized, 'Rox User') AS display_name
            FROM team_join_applications a
            LEFT JOIN handles h
              ON h.owner_kind = 'account' AND h.account_id = a.account_id AND h.state = 'active'
            LEFT JOIN public_profiles pp
              ON pp.owner_kind = 'account' AND pp.owner_id = a.account_id
            WHERE a.team_id = $1
              AND a.status = 'pending'
            ORDER BY a.created_at DESC
            "#,
        )
        .bind(team_id)
        .fetch_all(db)
        .await
        .map_err(|err| CabinetError::internal("failed to load team applications", err))?;

        app_rows
            .into_iter()
            .filter_map(|row| {
                let id: Uuid = row.try_get("id").ok()?;
                let handle: String = row.try_get("handle").unwrap_or_default();
                let display_name: String = row
                    .try_get("display_name")
                    .unwrap_or_else(|_| "Rox User".to_owned());
                let created_at: DateTime<Utc> = row.try_get("created_at").ok()?;
                let note: Option<String> = row.try_get("note").ok()?;
                Some(TeamJoinApplicationItem {
                    id: id.to_string(),
                    handle,
                    display_name,
                    requested_at: created_at.to_rfc3339(),
                    note: note.filter(|s| !s.trim().is_empty()),
                })
            })
            .collect()
    } else {
        Vec::new()
    };

    let team_sa = sqlx::query(
        r#"
        SELECT quota_bytes, used_bytes, reserved_bytes, deficit_bytes
        FROM storage_accounts
        WHERE owner_kind = 'team'
          AND owner_id = $1
        "#,
    )
    .bind(team_id)
    .fetch_optional(db)
    .await
    .map_err(|err| CabinetError::internal("failed to load team shared drive", err))?;

    let (base_quota_bytes, used_bytes, reserved_bytes, deficit_bytes) = match team_sa {
        Some(row) => (
            row.try_get::<i64, _>("quota_bytes")
                .unwrap_or(TEAM_BASE_QUOTA_BYTES),
            row.try_get::<i64, _>("used_bytes").unwrap_or(0),
            row.try_get::<i64, _>("reserved_bytes").unwrap_or(0),
            row.try_get::<i64, _>("deficit_bytes").unwrap_or(0),
        ),
        None => (TEAM_BASE_QUOTA_BYTES, 0, 0, 0),
    };

    let contrib_summary = sqlx::query(
        r#"
        SELECT
            COUNT(*) FILTER (WHERE c.consented_cap_bytes > 0)::bigint AS contributor_count,
            COALESCE(SUM(
                LEAST(
                    c.consented_cap_bytes,
                    GREATEST(
                        0,
                        COALESCE(sa.quota_bytes, $2) - COALESCE(sa.used_bytes, 0) - COALESCE(sa.reserved_bytes, 0)
                    )
                )
            ), 0)::bigint AS total_contribution
        FROM team_storage_contributions c
        LEFT JOIN storage_accounts sa
          ON sa.owner_kind = 'account' AND sa.owner_id = c.account_id
        WHERE c.team_id = $1
        "#,
    )
    .bind(team_id)
    .bind(PERSONAL_QUOTA_BYTES)
    .fetch_one(db)
    .await
    .map_err(|err| CabinetError::internal("failed to load team contribution summary", err))?;

    let contributor_count: i64 = contrib_summary.try_get("contributor_count").unwrap_or(0);
    let total_member_contribution_bytes: i64 =
        contrib_summary.try_get("total_contribution").unwrap_or(0);
    let free_bytes = base_quota_bytes
        .saturating_add(total_member_contribution_bytes)
        .saturating_sub(used_bytes)
        .saturating_sub(reserved_bytes)
        .max(0);

    Ok(TeamWorkspaceSnapshot {
        team_id: team_id.to_string(),
        team_name,
        handle,
        viewer_role,
        visibility,
        published_channels,
        invite_code,
        applications,
        shared_drive: TeamSharedDriveSummary {
            base_quota_bytes,
            total_member_contribution_bytes,
            contributor_count,
            used_bytes,
            free_bytes,
            deficit_bytes,
        },
    })
}

async fn load_active_team_invite_code(
    db: &PgPool,
    keyring: Option<&InviteLinkV2Keyring>,
    team_id: Uuid,
) -> Result<String, CabinetError> {
    if let Some(keyring) = keyring
        && let Some(row) = sqlx::query(
            r#"
            SELECT generation, token_ciphertext
            FROM team_invite_links_v2
            WHERE team_id = $1
              AND revoked_at IS NULL
              AND (expires_at IS NULL OR expires_at > NOW())
            ORDER BY generation DESC
            LIMIT 1
            "#,
        )
        .bind(team_id)
        .fetch_optional(db)
        .await
        .map_err(|err| CabinetError::internal("failed to load team invite link", err))?
    {
        let generation: i32 = row.try_get("generation").unwrap_or(1);
        let ciphertext: Vec<u8> = row.try_get("token_ciphertext").unwrap_or_default();
        if let Ok(code) = keyring.decrypt_code(team_id, generation, &ciphertext) {
            return Ok(code);
        }
    }

    let legacy =
        sqlx::query_scalar::<_, Uuid>("SELECT token FROM team_invite_link WHERE team_id = $1")
            .bind(team_id)
            .fetch_optional(db)
            .await
            .map_err(|err| CabinetError::internal("failed to load legacy invite link", err))?;

    Ok(legacy.map(|id| id.to_string()).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use async_trait::async_trait;
    use axum::body::Body;
    use axum::http::Request as HttpRequest;
    use bot_id::BotId;
    use rootcause::Report;
    use rox_authorization_core::models::{
        AuthorizedUserApiKey, InternalIdentityClaims, RoxAuthorizationError, ValidatedCredential,
        ValidatedIdentity,
    };
    use serde_json::{Value, json};
    use shared_types::user::UserContext;
    use tower::ServiceExt;

    use crate::service::inference_keys::{InferenceKeyError, OmniRouteCoreConfig};

    use super::*;

    #[derive(Clone)]
    struct TestAuthService {
        tokens: HashMap<String, String>,
    }

    impl TestAuthService {
        fn new(tokens: HashMap<String, String>) -> Self {
            Self { tokens }
        }
    }

    fn user_ctx(email: &str) -> UserContext {
        UserContext {
            user_id: format!("macro|{email}"),
            fusion_user_id: format!("fa-{email}"),
            permissions: None,
            organization_id: None,
        }
    }

    impl RoxAuthorizationService for TestAuthService {
        async fn authorize(&self, jwt: &str) -> Result<UserContext, Report<RoxAuthorizationError>> {
            self.authorize_identity(jwt).await.map(|cred| UserContext {
                user_id: cred.identity.user_id,
                fusion_user_id: cred.identity.fusion_user_id,
                permissions: cred.identity.permissions,
                organization_id: cred.identity.organization_id,
            })
        }

        async fn authorize_identity(
            &self,
            jwt: &str,
        ) -> Result<ValidatedCredential, Report<RoxAuthorizationError>> {
            if jwt == "agent-token" {
                return Ok(ValidatedCredential {
                    origin: CredentialOrigin::RoxApiJwt,
                    identity: ValidatedIdentity {
                        agent_id: Some(BotId::new_from_uuid(Uuid::now_v7())),
                        agent_via: Some("TestAgent".to_owned()),
                        routine_id: None,
                        artifact_id: None,
                        user_id: "macro|agent@external.example".to_owned(),
                        fusion_user_id: "fa-agent".to_owned(),
                        organization_id: None,
                        permissions: None,
                    },
                });
            }
            if let Some(email) = self.tokens.get(jwt) {
                return Ok(ValidatedCredential::session(user_ctx(email)));
            }
            Err(Report::new(RoxAuthorizationError::InvalidCredentials))
        }

        async fn authorize_internal(
            &self,
            _provided_key: &str,
            _claims: InternalIdentityClaims,
        ) -> Result<Option<UserContext>, Report<RoxAuthorizationError>> {
            Err(Report::new(RoxAuthorizationError::InvalidCredentials))
        }

        async fn authorize_user_api_key(
            &self,
            _api_key: &str,
        ) -> Result<AuthorizedUserApiKey, Report<RoxAuthorizationError>> {
            Err(Report::new(RoxAuthorizationError::InvalidCredentials))
        }
    }

    struct MapAccountResolver {
        accounts: HashMap<String, Uuid>,
    }

    #[async_trait]
    impl AccountIdResolver for MapAccountResolver {
        async fn resolve_account_id(
            &self,
            user: &RoxUserAuthentication,
        ) -> Result<Option<Uuid>, InferenceKeyError> {
            Ok(self.accounts.get(&user.user_context.user_id).copied())
        }
    }

    #[allow(clippy::disallowed_methods)]
    async fn connect_test_db() -> Option<PgPool> {
        let database_url = std::env::var("DATABASE_URL").ok()?;
        Some(
            PgPool::connect(&database_url)
                .await
                .expect("connect to DATABASE_URL"),
        )
    }

    struct AccountFixture {
        account_id: Uuid,
        rox_user_id: Uuid,
        user_id: String,
        email: String,
        handle: String,
    }

    impl AccountFixture {
        async fn seed(pool: &PgPool, tag: &str) -> Self {
            let account_id = Uuid::now_v7();
            let rox_user_id = Uuid::now_v7();
            let suffix = &account_id.simple().to_string()[..8];
            let handle = format!("cab{tag}{suffix}");
            let email = format!("cab-{tag}-{suffix}@external.example");
            let user_id = format!("macro|{email}");
            let stripe_id = format!("cus_cab_{tag}_{suffix}");

            sqlx::query(
                "INSERT INTO accounts (id, status, plan_tier, activated_at) VALUES ($1, 'active', 'rox_pilot', NOW())",
            )
            .bind(account_id)
            .execute(pool)
            .await
            .expect("insert account");

            sqlx::query(
                "INSERT INTO rox_user (id, username, stripe_customer_id, email, has_trialed) VALUES ($1, $2, $3, $4, false)",
            )
            .bind(rox_user_id)
            .bind(&handle)
            .bind(&stripe_id)
            .bind(&email)
            .execute(pool)
            .await
            .expect("insert rox_user");

            sqlx::query(
                r#"INSERT INTO "User" (id, email, name, rox_user_id) VALUES ($1, $2, $3, $4)"#,
            )
            .bind(&user_id)
            .bind(&email)
            .bind(format!("User {tag}"))
            .bind(rox_user_id)
            .execute(pool)
            .await
            .expect("insert User");

            sqlx::query(
                "INSERT INTO account_user_links (account_id, rox_user_id, user_profile_id, is_primary) VALUES ($1, $2, $3, TRUE)",
            )
            .bind(account_id)
            .bind(rox_user_id)
            .bind(&user_id)
            .execute(pool)
            .await
            .expect("insert account_user_links");

            sqlx::query(
                "INSERT INTO handles (normalized, owner_kind, account_id, state) VALUES ($1, 'account', $2, 'active')",
            )
            .bind(&handle)
            .bind(account_id)
            .execute(pool)
            .await
            .expect("insert handle");

            sqlx::query(
                "INSERT INTO storage_accounts (owner_kind, owner_id, quota_bytes) VALUES ('account', $1, $2)",
            )
            .bind(account_id)
            .bind(PERSONAL_QUOTA_BYTES)
            .execute(pool)
            .await
            .expect("insert storage_accounts");

            Self {
                account_id,
                rox_user_id,
                user_id,
                email,
                handle,
            }
        }

        async fn insert_passkey(&self, pool: &PgPool, label: &str) -> Uuid {
            let id = Uuid::now_v7();
            let cred_id = id.as_bytes().to_vec();
            sqlx::query(
                r#"
                INSERT INTO webauthn_credentials (
                    id, account_id, credential_id, public_key_cose, sign_count, transports, label
                )
                VALUES ($1, $2, $3, $4, 0, ARRAY['internal'], $5)
                "#,
            )
            .bind(id)
            .bind(self.account_id)
            .bind(cred_id)
            .bind(vec![0xa1u8, 0x01, 0x02])
            .bind(label)
            .execute(pool)
            .await
            .expect("insert passkey");
            id
        }

        async fn cleanup(&self, pool: &PgPool) {
            let team_ids: Vec<Uuid> = sqlx::query_scalar(
                "SELECT id FROM team WHERE owner_id = $1 UNION SELECT team_id FROM team_user WHERE user_id = $1",
            )
            .bind(&self.user_id)
            .fetch_all(pool)
            .await
            .unwrap_or_default();

            for tid in &team_ids {
                let _ = sqlx::query("DELETE FROM team_join_applications WHERE team_id = $1")
                    .bind(tid)
                    .execute(pool)
                    .await;
                let _ = sqlx::query("DELETE FROM team_invite_links_v2 WHERE team_id = $1")
                    .bind(tid)
                    .execute(pool)
                    .await;
                let _ = sqlx::query("DELETE FROM team_storage_contributions WHERE team_id = $1")
                    .bind(tid)
                    .execute(pool)
                    .await;
                let _ = sqlx::query(
                    "DELETE FROM provisioning_operations WHERE owner_kind = 'team' AND owner_id = $1",
                )
                .bind(tid)
                .execute(pool)
                .await;
                let _ = sqlx::query("DELETE FROM domain_outbox WHERE aggregate_id = $1")
                    .bind(tid)
                    .execute(pool)
                    .await;
                let _ = sqlx::query(
                    "DELETE FROM storage_accounts WHERE owner_kind = 'team' AND owner_id = $1",
                )
                .bind(tid)
                .execute(pool)
                .await;
                let _ = sqlx::query(
                    "DELETE FROM public_profiles WHERE owner_kind = 'team' AND owner_id = $1",
                )
                .bind(tid)
                .execute(pool)
                .await;
                let _ = sqlx::query("DELETE FROM handles WHERE team_id = $1")
                    .bind(tid)
                    .execute(pool)
                    .await;
                let _ = sqlx::query("DELETE FROM team_user WHERE team_id = $1")
                    .bind(tid)
                    .execute(pool)
                    .await;
                let _ = sqlx::query("DELETE FROM team WHERE id = $1")
                    .bind(tid)
                    .execute(pool)
                    .await;
            }

            let _ = sqlx::query("DELETE FROM team_join_applications WHERE account_id = $1")
                .bind(self.account_id)
                .execute(pool)
                .await;
            let _ = sqlx::query("DELETE FROM team_storage_contributions WHERE account_id = $1")
                .bind(self.account_id)
                .execute(pool)
                .await;
            let _ = sqlx::query(
                "DELETE FROM storage_object_providers WHERE owner_kind = 'account' AND owner_id = $1",
            )
            .bind(self.account_id)
            .execute(pool)
            .await;
            let _ = sqlx::query(
                "DELETE FROM storage_reservations WHERE owner_kind = 'account' AND owner_id = $1",
            )
            .bind(self.account_id)
            .execute(pool)
            .await;
            let _ = sqlx::query(
                "DELETE FROM storage_accounts WHERE owner_kind = 'account' AND owner_id = $1",
            )
            .bind(self.account_id)
            .execute(pool)
            .await;
            let _ = sqlx::query("DELETE FROM rox_mailboxes WHERE account_id = $1")
                .bind(self.account_id)
                .execute(pool)
                .await;
            let _ = sqlx::query("DELETE FROM rox_registration_sessions WHERE account_id = $1")
                .bind(self.account_id)
                .execute(pool)
                .await;
            let _ = sqlx::query("DELETE FROM webauthn_challenges WHERE account_id = $1")
                .bind(self.account_id)
                .execute(pool)
                .await;
            let _ = sqlx::query("DELETE FROM webauthn_credentials WHERE account_id = $1")
                .bind(self.account_id)
                .execute(pool)
                .await;
            let _ = sqlx::query(
                "DELETE FROM provisioning_operations WHERE owner_kind = 'account' AND owner_id = $1",
            )
            .bind(self.account_id)
            .execute(pool)
            .await;
            let _ = sqlx::query(
                "DELETE FROM published_channels WHERE owner_kind = 'account' AND owner_id = $1",
            )
            .bind(self.account_id)
            .execute(pool)
            .await;
            let _ = sqlx::query(
                "DELETE FROM public_profiles WHERE owner_kind = 'account' AND owner_id = $1",
            )
            .bind(self.account_id)
            .execute(pool)
            .await;
            let _ = sqlx::query("DELETE FROM handles WHERE normalized = $1 OR account_id = $2")
                .bind(&self.handle)
                .bind(self.account_id)
                .execute(pool)
                .await;
            let _ = sqlx::query("DELETE FROM account_user_links WHERE account_id = $1")
                .bind(self.account_id)
                .execute(pool)
                .await;
            let _ = sqlx::query(r#"DELETE FROM "User" WHERE id = $1"#)
                .bind(&self.user_id)
                .execute(pool)
                .await;
            let _ = sqlx::query("DELETE FROM rox_user WHERE id = $1")
                .bind(self.rox_user_id)
                .execute(pool)
                .await;
            let _ = sqlx::query("DELETE FROM accounts WHERE id = $1")
                .bind(self.account_id)
                .execute(pool)
                .await;
        }
    }

    fn build_app_with_flags(
        pool: PgPool,
        fixtures: &[(&str, &AccountFixture)],
        dry_run_override: Option<bool>,
        flags: RoxAccountFlags,
    ) -> Router {
        let mut tokens = HashMap::new();
        let mut accounts = HashMap::new();
        for (token, fixture) in fixtures {
            tokens.insert((*token).to_owned(), fixture.email.clone());
            accounts.insert(fixture.user_id.clone(), fixture.account_id);
        }

        let auth = TestAuthService::new(tokens);
        let mut state = AccountCabinetState::new(
            pool,
            RoxAuthorizationState::new(Arc::new(auth)),
            Arc::new(MapAccountResolver { accounts }),
        );
        state.invite_keyring = Some(InviteLinkV2Keyring::ephemeral_for_tests());
        state.diagnostic_dry_run_override = dry_run_override;
        state.flags_override = Some(flags);
        router_with_state(state)
    }

    fn build_app(
        pool: PgPool,
        fixtures: &[(&str, &AccountFixture)],
        dry_run_override: Option<bool>,
    ) -> Router {
        build_app_with_flags(
            pool,
            fixtures,
            dry_run_override,
            RoxAccountFlags::all_enabled(),
        )
    }

    async fn read_json(resp: Response) -> Value {
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .expect("read body");
        serde_json::from_slice(&bytes).expect("decode json")
    }

    fn quota_app(
        core: Option<(&wiremock::MockServer, &str)>,
        account_id: Uuid,
        other_account_id: Uuid,
    ) -> Router {
        let auth = TestAuthService::new(HashMap::from([
            ("browser-token".to_owned(), "alice@example.com".to_owned()),
            ("other-token".to_owned(), "bob@example.com".to_owned()),
        ]));
        let accounts = HashMap::from([
            ("macro|alice@example.com".to_owned(), account_id),
            ("macro|bob@example.com".to_owned(), other_account_id),
        ]);
        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy("postgres://postgres@127.0.0.1/unused")
            .unwrap();
        let mut state = AccountCabinetState::new(
            pool,
            RoxAuthorizationState::new(Arc::new(auth)),
            Arc::new(MapAccountResolver { accounts }),
        );
        if let Some((core, token)) = core {
            state.account_quotas_core = Ok(Arc::new(
                OmniRouteCoreClient::new(OmniRouteCoreConfig::new(core.uri(), token)).unwrap(),
            ));
        }
        router_with_state(state)
    }

    #[tokio::test]
    async fn quota_bridge_reads_only_self_live_and_never_exposes_source_metadata() {
        use wiremock::{Mock, MockServer, ResponseTemplate, matchers::*};

        let core = MockServer::start().await;
        let self_id = Uuid::from_u128(1);
        let other_id = Uuid::from_u128(2);
        let app = quota_app(Some((&core, "management-token")), self_id, other_id);
        let expected_pool = json!({
            "familyLabel": "Семейство Claude",
            "unit": "ru",
            "windowKind": "5h",
            "limitAmount": 32.0,
            "usedAmount": 32.0,
            "remainingAmount": 0.0,
            "resetAt": "2026-12-21T14:00:00Z",
            "fallbackActive": true
        });
        let mut generic_pool = expected_pool.clone();
        generic_pool["familyLabel"] = json!("Модели ИИ");
        let expected = json!({
            "aiPaused": false,
            "freeFallbackEnabled": true,
            "freeFallbackModels": [],
            "anyFallbackActive": true,
            "pools": [expected_pool, generic_pool]
        });
        let mut upstream = expected.clone();
        upstream["accountId"] = json!(self_id);
        upstream["freeFallbackModels"] = json!(["private-connection/private-model"]);
        upstream["pools"][0]["sourceId"] = json!("private-source-id");
        upstream["pools"][0]["sourceName"] = json!("private-subscription");
        upstream["pools"][0]["poolId"] = json!("internal-pool-id");
        upstream["pools"][0]["overcommitPct"] = json!(175);
        upstream["pools"][1]["familyLabel"] = json!("private-subscription");

        Mock::given(method("GET"))
            .and(path(format!("/rox/accounts/{self_id}/quotas")))
            .and(header("authorization", "Bearer management-token"))
            .and(headers("cache-control", vec!["no-cache", "no-store"]))
            .and(|request: &wiremock::Request| request.url.query().is_none())
            .respond_with(ResponseTemplate::new(200).set_body_json(upstream))
            .expect(2)
            .mount(&core)
            .await;

        let route = format!("/account/quotas?accountId={other_id}");
        let unauthenticated = app
            .clone()
            .oneshot(
                HttpRequest::get(route.as_str())
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauthenticated.status(), StatusCode::UNAUTHORIZED);
        let delegated = app
            .clone()
            .oneshot(
                HttpRequest::get(route.as_str())
                    .header("authorization", "Bearer browser-token")
                    .header("x-rox-target-account-id", other_id.to_string())
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(delegated.status(), StatusCode::FORBIDDEN);

        for _ in 0..2 {
            let response = app
                .clone()
                .oneshot(
                    HttpRequest::get(route.as_str())
                        .header("authorization", "Bearer browser-token")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            assert_eq!(response.headers()[CACHE_CONTROL], "no-store");
            assert_eq!(read_json(response).await, expected);
        }
        assert_eq!(core.received_requests().await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn quota_bridge_distinguishes_missing_configuration_offline_and_live_empty() {
        use wiremock::{Mock, MockServer, ResponseTemplate, matchers::*};

        let core = MockServer::start().await;
        let self_id = Uuid::from_u128(1);
        let other_id = Uuid::from_u128(2);
        let request = || {
            HttpRequest::get("/account/quotas")
                .header("authorization", "Bearer browser-token")
                .body(Body::empty())
                .unwrap()
        };

        for core_config in [None, Some((&core, " "))] {
            let response = quota_app(core_config, self_id, other_id)
                .oneshot(request())
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
            assert_eq!(response.headers()[CACHE_CONTROL], "no-store");
            let body = read_json(response).await;
            assert_eq!(body["code"], "account_quotas_not_configured");
            assert!(body.get("pools").is_none());
        }
        assert!(core.received_requests().await.unwrap().is_empty());

        let live_app = quota_app(Some((&core, "management-token")), self_id, other_id);
        for unavailable in [
            ResponseTemplate::new(503).set_body_json(json!({"error": "private-core-error"})),
            ResponseTemplate::new(401).set_body_json(json!({"error": "private-core-error"})),
            ResponseTemplate::new(200).set_body_json(json!({"pools": []})),
        ] {
            Mock::given(path(format!("/rox/accounts/{self_id}/quotas")))
                .respond_with(unavailable)
                .expect(1)
                .mount(&core)
                .await;
            let response = live_app.clone().oneshot(request()).await.unwrap();
            assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
            assert_eq!(response.headers()[CACHE_CONTROL], "no-store");
            let body = read_json(response).await;
            assert_eq!(body["code"], "account_quotas_unavailable");
            assert!(body.get("pools").is_none());
            assert!(!body.to_string().contains("private-core-error"));
            core.verify().await;
            core.reset().await;
        }

        let empty = json!({
            "aiPaused": false,
            "freeFallbackEnabled": false,
            "freeFallbackModels": [],
            "anyFallbackActive": false,
            "pools": []
        });
        Mock::given(path(format!("/rox/accounts/{self_id}/quotas")))
            .respond_with(ResponseTemplate::new(200).set_body_json(&empty))
            .expect(1)
            .mount(&core)
            .await;
        let response = live_app.oneshot(request()).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(read_json(response).await, empty);
    }

    #[test]
    fn unit_safe_https_url_and_slug_and_invite_extraction() {
        assert!(is_safe_https_url("https://rox.one/docs"));
        assert!(!is_safe_https_url("http://rox.one"));
        assert!(!is_safe_https_url("javascript:alert(1)"));
        assert!(!is_safe_https_url("not a url"));

        assert_eq!(derive_team_slug("acme-lab"), "ACME_LAB");
        assert_eq!(derive_team_slug("12345"), "ROX");
        assert_eq!(
            extract_invite_code("https://rox.one/@acme/join/secret123?utm=1"),
            "secret123"
        );
        assert_eq!(extract_invite_code("  rawcode  "), "rawcode");
    }

    #[tokio::test]
    async fn unauthenticated_and_program_requests_are_rejected() {
        let Some(pool) = connect_test_db().await else {
            return;
        };
        let app = build_app(pool, &[], Some(false));

        for (method, path) in [
            ("GET", "/account/overview"),
            ("POST", "/account/provisioning/retry"),
            ("GET", "/account/profile"),
            ("GET", "/account/security"),
            ("GET", "/account/mail"),
            ("GET", "/account/storage"),
        ] {
            let req = HttpRequest::builder()
                .method(method)
                .uri(path)
                .body(Body::empty())
                .unwrap();
            let resp = app.clone().oneshot(req).await.unwrap();
            assert_eq!(
                resp.status(),
                StatusCode::UNAUTHORIZED,
                "{method} {path} must require authentication"
            );
        }

        // Agent token must be rejected with 403.
        let agent_resp = app
            .clone()
            .oneshot(
                HttpRequest::get("/account/overview")
                    .header("authorization", "Bearer agent-token")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(agent_resp.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn passkeys_enforce_webauthn_ceremony_idor_and_last_passkey_protection() {
        let Some(pool) = connect_test_db().await else {
            return;
        };

        let alice = AccountFixture::seed(&pool, "pk1").await;
        let bob = AccountFixture::seed(&pool, "pk2").await;
        let pk_a1 = alice.insert_passkey(&pool, "MacBook Pro").await;
        let pk_a2 = alice.insert_passkey(&pool, "YubiKey").await;
        let pk_b1 = bob.insert_passkey(&pool, "Bob Phone").await;

        let app = build_app(
            pool.clone(),
            &[("alice", &alice), ("bob", &bob)],
            Some(false),
        );

        // 1. POST /account/passkeys MUST NEVER create an unverified passkey.
        let bypass_resp = app
            .clone()
            .oneshot(
                HttpRequest::post("/account/passkeys")
                    .header("authorization", "Bearer alice")
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "name": "Forged" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bypass_resp.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let bypass_body = read_json(bypass_resp).await;
        assert_eq!(bypass_body["code"], "webauthn_ceremony_required");
        let count_after_bypass: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM webauthn_credentials WHERE account_id = $1 AND revoked_at IS NULL",
        )
        .bind(alice.account_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(count_after_bypass, 2);

        // 2. Foreign passkey rename (IDOR) -> 404.
        let foreign_rename = app
            .clone()
            .oneshot(
                HttpRequest::patch(format!("/account/passkeys/{pk_b1}"))
                    .header("authorization", "Bearer alice")
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "name": "Hijacked" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(foreign_rename.status(), StatusCode::NOT_FOUND);

        // 3. Foreign passkey revoke (IDOR) -> 404.
        let foreign_revoke = app
            .clone()
            .oneshot(
                HttpRequest::delete(format!("/account/passkeys/{pk_b1}"))
                    .header("authorization", "Bearer alice")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(foreign_revoke.status(), StatusCode::NOT_FOUND);

        // 4. Owner renames own passkey -> 204 and persists.
        let rename_ok = app
            .clone()
            .oneshot(
                HttpRequest::patch(format!("/account/passkeys/{pk_a1}"))
                    .header("authorization", "Bearer alice")
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "name": "Work MacBook" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rename_ok.status(), StatusCode::NO_CONTENT);

        // 5. Revoke first of two passkeys -> 204.
        let revoke_first = app
            .clone()
            .oneshot(
                HttpRequest::delete(format!("/account/passkeys/{pk_a2}"))
                    .header("authorization", "Bearer alice")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(revoke_first.status(), StatusCode::NO_CONTENT);

        // 6. Revoke last remaining active passkey -> 409 Conflict!
        let revoke_last = app
            .clone()
            .oneshot(
                HttpRequest::delete(format!("/account/passkeys/{pk_a1}"))
                    .header("authorization", "Bearer alice")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(revoke_last.status(), StatusCode::CONFLICT);
        let last_err = read_json(revoke_last).await;
        assert_eq!(last_err["code"], "last_passkey_protected");

        // 7. GET /account/security reflects renamed passkey, excludes revoked passkey, and lists registration sessions.
        let reg_hash = vec![0x42u8; 32];
        let reg_session_id = opaque_registration_session_id(&reg_hash);
        sqlx::query(
            "INSERT INTO rox_registration_sessions (token_hash, account_id, email, expires_at) VALUES ($1, $2, $3, NOW() + INTERVAL '10 minutes')",
        )
        .bind(&reg_hash)
        .bind(alice.account_id)
        .bind(&alice.email)
        .execute(&pool)
        .await
        .unwrap();

        let sec_resp = app
            .clone()
            .oneshot(
                HttpRequest::get("/account/security")
                    .header("authorization", "Bearer alice")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(sec_resp.status(), StatusCode::OK);
        let sec: SecurityDevicesSnapshot =
            serde_json::from_value(read_json(sec_resp).await).unwrap();
        assert_eq!(sec.passkeys.len(), 1);
        assert_eq!(sec.passkeys[0].name, "Work MacBook");
        assert_eq!(sec.external_sign_in_email, alice.email);
        assert!(
            sec.sessions
                .iter()
                .any(|s| s.id == CURRENT_SESSION_ID && s.current)
        );
        assert!(
            sec.sessions
                .iter()
                .any(|s| s.id == reg_session_id && !s.current)
        );

        // 8. Bob cannot revoke Alice's session (IDOR -> 404); Alice cannot revoke "current" (409).
        let foreign_session_revoke = app
            .clone()
            .oneshot(
                HttpRequest::delete(format!("/account/sessions/{reg_session_id}"))
                    .header("authorization", "Bearer bob")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(foreign_session_revoke.status(), StatusCode::NOT_FOUND);

        let current_session_revoke = app
            .clone()
            .oneshot(
                HttpRequest::delete("/account/sessions/current")
                    .header("authorization", "Bearer alice")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(current_session_revoke.status(), StatusCode::CONFLICT);

        // 9. Alice revokes her other sessions -> 204.
        let revoke_others = app
            .clone()
            .oneshot(
                HttpRequest::delete("/account/sessions/others")
                    .header("authorization", "Bearer alice")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(revoke_others.status(), StatusCode::NO_CONTENT);

        alice.cleanup(&pool).await;
        bob.cleanup(&pool).await;
    }

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn owner_directory_grant_changes_overview_but_not_subscription(pool: PgPool) {
        let alice = AccountFixture::seed(&pool, "grant").await;
        let caller = AuthenticatedAccount {
            account_id: alice.account_id,
            user_id: alice.user_id,
            email: alice.email,
        };
        let mut tx = pool.begin().await.unwrap();
        crate::service::owner_directory::execute(
            &mut tx,
            Uuid::now_v7(),
            Uuid::now_v7(),
            &serde_json::json!({
                "action":"assign", "account_id":caller.account_id, "plan_tier":"premium",
                "starts_at":Utc::now() - chrono::Duration::hours(1),
                "ends_at":Utc::now() + chrono::Duration::days(1),
            }),
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        let snapshot = load_overview_snapshot(&pool, &caller, RoxAccountFlags::all_enabled())
            .await
            .unwrap();
        assert_eq!(snapshot.plan_tier, "premium");
        assert_eq!(snapshot.plan_source, "manual");
        assert_eq!(snapshot.subscription_tier, "rox_pilot");
        assert!(snapshot.plan_expires_at.is_some());
    }

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn overview_exposes_account_state_with_unknown_resources(pool: PgPool) {
        let alice = AccountFixture::seed(&pool, "state").await;
        let mut tx = pool.begin().await.unwrap();
        account_state::ensure_contract_in_tx(
            &mut *tx,
            alice.account_id,
            account_state::AccountKind::Human,
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();

        let caller = AuthenticatedAccount {
            account_id: alice.account_id,
            user_id: alice.user_id,
            email: alice.email,
        };
        let snapshot = load_overview_snapshot(&pool, &caller, RoxAccountFlags::all_enabled())
            .await
            .unwrap();
        assert_eq!(snapshot.account_state.account_id, alice.account_id);
        assert!(snapshot.account_state.contract_version >= 1);
        let mailbox = snapshot
            .account_state
            .resources
            .iter()
            .find(|resource| resource.resource_kind == "mailbox")
            .expect("mailbox desired resource");
        assert_eq!(mailbox.state, account_state::ResourceState::Unknown);
        assert!(mailbox.reason.is_some());
        let quota = snapshot
            .account_state
            .resources
            .iter()
            .find(|resource| resource.resource_kind == "quota")
            .expect("quota desired resource");
        assert_eq!(quota.state, account_state::ResourceState::Unknown);
        assert!(!snapshot.account_state.all_required_ready);
    }

    #[tokio::test]
    async fn profile_overview_provisioning_retry_mail_and_storage_match_api_schema() {
        let Some(pool) = connect_test_db().await else {
            return;
        };

        let alice = AccountFixture::seed(&pool, "ov1").await;
        let _pk = alice.insert_passkey(&pool, "Laptop").await;

        // Seed a failed provisioning op and a trash object.
        let op_id = Uuid::now_v7();
        sqlx::query(
            r#"
            INSERT INTO provisioning_operations (
                id, owner_kind, owner_id, resource_kind, slot, operation_id, state, error_code
            )
            VALUES ($1, 'account', $2, 'mailbox', 'primary', $3, 'retryable', 'provider_timeout')
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(alice.account_id)
        .bind(op_id)
        .execute(&pool)
        .await
        .unwrap();

        sqlx::query(
            r#"
            INSERT INTO storage_object_providers (
                object_id, version_id, provider, plaintext_sha256, size_bytes, owner_kind, owner_id
            )
            VALUES ('trash/old.bin', 'v1', 's3', 'abc', 4096, 'account', $1)
            "#,
        )
        .bind(alice.account_id)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "UPDATE storage_accounts SET used_bytes = 4096 WHERE owner_kind = 'account' AND owner_id = $1",
        )
        .bind(alice.account_id)
        .execute(&pool)
        .await
        .unwrap();

        let app = build_app(pool.clone(), &[("alice", &alice)], Some(false));

        // PATCH /account/profile updates visibility, dmPolicy, bio, links, and NEVER leaks external email.
        let patch_resp = app
            .clone()
            .oneshot(
                HttpRequest::patch("/account/profile")
                    .header("authorization", "Bearer alice")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "displayName": "Alice Rox",
                            "bio": "Building with Rox",
                            "links": ["https://rox.one"],
                            "visibility": "public",
                            "showRoxEmail": true,
                            "allowIndexing": false,
                            "dmPolicy": "friends"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(patch_resp.status(), StatusCode::OK);
        let profile_val = read_json(patch_resp).await;
        assert!(!profile_val.to_string().contains(&alice.email));
        let profile: ProfilePrivacySnapshot = serde_json::from_value(profile_val).unwrap();
        assert_eq!(profile.visibility, ProfileVisibility::Public);
        assert_eq!(profile.dm_policy, DmPolicy::Friends);
        assert_eq!(profile.display_name, "Alice Rox");
        assert!(profile.show_rox_email);

        // GET /account/overview returns exact OverviewSnapshot camelCase schema.
        let ov_resp = app
            .clone()
            .oneshot(
                HttpRequest::get("/account/overview")
                    .header("authorization", "Bearer alice")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ov_resp.status(), StatusCode::OK);
        let ov_val = read_json(ov_resp).await;
        assert!(!ov_val.to_string().contains(&alice.email));
        assert!(ov_val.get("accountId").is_some());
        assert!(ov_val.get("roxEmail").is_some());
        assert!(ov_val.get("profileVisibility").is_some());
        assert!(ov_val.get("delayNotice").is_some());
        let ov: OverviewSnapshot = serde_json::from_value(ov_val).unwrap();
        assert_eq!(ov.passkey_count, 1);
        assert_eq!(ov.plan_tier, "rox_pilot");
        assert_eq!(ov.plan_source, "account");
        assert_eq!(ov.subscription_tier, "rox_pilot");
        assert!(ov.plan_expires_at.is_none());
        assert_eq!(ov.storage.quota_bytes, PERSONAL_QUOTA_BYTES);

        // Dry-run retry MUST NOT mutate provisioning_operations.
        let dry_app = build_app(pool.clone(), &[("alice", &alice)], Some(true));
        let dry_resp = dry_app
            .oneshot(
                HttpRequest::post("/account/provisioning/retry")
                    .header("authorization", "Bearer alice")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(dry_resp.status(), StatusCode::OK);
        assert_eq!(
            dry_resp
                .headers()
                .get(DIAGNOSTIC_DRY_RUN_HEADER)
                .and_then(|v| v.to_str().ok()),
            Some("true")
        );
        let state_after_dry: String =
            sqlx::query_scalar("SELECT state FROM provisioning_operations WHERE operation_id = $1")
                .bind(op_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(state_after_dry, "retryable");

        // Live retry resets failed op to pending.
        let retry_resp = app
            .clone()
            .oneshot(
                HttpRequest::post("/account/provisioning/retry")
                    .header("authorization", "Bearer alice")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(retry_resp.status(), StatusCode::OK);
        let state_after_retry: String =
            sqlx::query_scalar("SELECT state FROM provisioning_operations WHERE operation_id = $1")
                .bind(op_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(state_after_retry, "pending");

        // PUT /account/mail/primary-sender rejects unowned address with 403 and accepts own @rox.one address.
        let bad_sender = app
            .clone()
            .oneshot(
                HttpRequest::put("/account/mail/primary-sender")
                    .header("authorization", "Bearer alice")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "address": "victim@rox.one" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_sender.status(), StatusCode::FORBIDDEN);

        let own_rox = format!("{}@rox.one", alice.handle);
        let ok_sender = app
            .clone()
            .oneshot(
                HttpRequest::put("/account/mail/primary-sender")
                    .header("authorization", "Bearer alice")
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "address": own_rox }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_sender.status(), StatusCode::OK);
        let mail_snap: RoxMailSnapshot =
            serde_json::from_value(read_json(ok_sender).await).unwrap();
        assert_eq!(mail_snap.primary_sender, own_rox);

        // POST /account/mail/retry returns RoxMailSnapshot.
        let mail_retry = app
            .clone()
            .oneshot(
                HttpRequest::post("/account/mail/retry")
                    .header("authorization", "Bearer alice")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(mail_retry.status(), StatusCode::OK);

        // GET /account/storage & DELETE /account/storage/trash.
        let st_resp = app
            .clone()
            .oneshot(
                HttpRequest::get("/account/storage")
                    .header("authorization", "Bearer alice")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(st_resp.status(), StatusCode::OK);
        let st: StoragePersonalSnapshot = serde_json::from_value(read_json(st_resp).await).unwrap();
        assert_eq!(st.quota_bytes, PERSONAL_QUOTA_BYTES);
        assert_eq!(st.trash_items_count, 1);
        assert_eq!(st.trash_bytes, 4096);

        let trash_resp = app
            .clone()
            .oneshot(
                HttpRequest::delete("/account/storage/trash")
                    .header("authorization", "Bearer alice")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(trash_resp.status(), StatusCode::OK);
        let st_after: StoragePersonalSnapshot =
            serde_json::from_value(read_json(trash_resp).await).unwrap();
        assert_eq!(st_after.trash_items_count, 0);
        assert_eq!(st_after.used_personal_bytes, 0);

        alice.cleanup(&pool).await;
    }

    #[tokio::test]
    async fn team_workspace_enforces_membership_admin_and_never_leaks_private_emails() {
        let Some(pool) = connect_test_db().await else {
            return;
        };

        let owner = AccountFixture::seed(&pool, "tm1").await;
        let outsider = AccountFixture::seed(&pool, "tm2").await;
        let applicant = AccountFixture::seed(&pool, "tm3").await;
        let app = build_app(
            pool.clone(),
            &[
                ("owner", &owner),
                ("outsider", &outsider),
                ("applicant", &applicant),
            ],
            Some(false),
        );

        let team_handle = format!("team{}", &owner.account_id.simple().to_string()[..8]);
        let create_resp = app
            .clone()
            .oneshot(
                HttpRequest::post("/account/teams")
                    .header("authorization", "Bearer owner")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "name": "Acme Lab", "handle": team_handle }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create_resp.status(), StatusCode::CREATED);
        let created: TeamWorkspaceSnapshot =
            serde_json::from_value(read_json(create_resp).await).unwrap();
        let team_id = created.team_id.clone();
        assert_eq!(created.viewer_role, TeamViewerRole::Owner);
        assert_eq!(created.shared_drive.base_quota_bytes, TEAM_BASE_QUOTA_BYTES);
        assert!(!created.invite_code.is_empty());

        // Outsider cannot read team workspace -> 403.
        let outsider_get = app
            .clone()
            .oneshot(
                HttpRequest::get(format!("/account/teams/{team_id}/workspace"))
                    .header("authorization", "Bearer outsider")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(outsider_get.status(), StatusCode::FORBIDDEN);

        // Seed pending join application for applicant.
        let app_id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO team_join_applications (id, team_id, account_id, status, note) VALUES ($1, $2, $3, 'pending', 'Please add me')",
        )
        .bind(app_id)
        .bind(Uuid::parse_str(&team_id).unwrap())
        .bind(applicant.account_id)
        .execute(&pool)
        .await
        .unwrap();

        // Owner sees pending application, NEVER applicant's private external email.
        let owner_ws_resp = app
            .clone()
            .oneshot(
                HttpRequest::get(format!("/account/teams/{team_id}/workspace"))
                    .header("authorization", "Bearer owner")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(owner_ws_resp.status(), StatusCode::OK);
        let owner_ws_val = read_json(owner_ws_resp).await;
        assert!(!owner_ws_val.to_string().contains(&applicant.email));
        assert!(!owner_ws_val.to_string().contains(&owner.email));
        let owner_ws: TeamWorkspaceSnapshot = serde_json::from_value(owner_ws_val).unwrap();
        assert_eq!(owner_ws.applications.len(), 1);
        assert_eq!(owner_ws.applications[0].handle, applicant.handle);

        // Outsider joins via invite code as regular member -> cannot approve applications (403).
        let join_resp = app
            .clone()
            .oneshot(
                HttpRequest::post("/account/teams/join")
                    .header("authorization", "Bearer outsider")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "invite": created.invite_code }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(join_resp.status(), StatusCode::OK);
        let joined: TeamWorkspaceSnapshot =
            serde_json::from_value(read_json(join_resp).await).unwrap();
        assert_eq!(joined.viewer_role, TeamViewerRole::Member);
        assert!(joined.applications.is_empty());

        let member_approve = app
            .clone()
            .oneshot(
                HttpRequest::post(format!("/account/teams/{team_id}/applications/{app_id}"))
                    .header("authorization", "Bearer outsider")
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "decision": "approve" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(member_approve.status(), StatusCode::FORBIDDEN);

        // A queued approval must not hold the application row, and must see
        // authorization changes committed by the competing owner command.
        let id = Uuid::parse_str(&team_id).unwrap();
        sqlx::query("UPDATE team_user SET team_role='admin' WHERE team_id=$1 AND user_id=$2")
            .bind(id)
            .bind(&outsider.user_id)
            .execute(&pool)
            .await
            .unwrap();
        let mut owner_review = pool.begin().await.unwrap();
        sqlx::query("SELECT id FROM team WHERE id=$1 FOR UPDATE")
            .bind(id)
            .fetch_one(&mut *owner_review)
            .await
            .unwrap();
        let waiting_approval = tokio::spawn(
            app.clone().oneshot(
                HttpRequest::post(format!("/account/teams/{team_id}/applications/{app_id}"))
                    .header("authorization", "Bearer outsider")
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "decision": "approve" }).to_string()))
                    .unwrap(),
            ),
        );
        tokio::time::timeout(std::time::Duration::from_secs(2), async {
            loop {
                if sqlx::query_scalar::<_, bool>(
                    "SELECT EXISTS (SELECT FROM pg_stat_activity
                     WHERE datname=current_database() AND wait_event_type='Lock'
                       AND query LIKE '/* cabinet application review */%')",
                )
                .fetch_one(&pool)
                .await
                .unwrap()
                {
                    break;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("approval should wait on the team, not the application");
        sqlx::query("SELECT id FROM team_join_applications WHERE id=$1 FOR UPDATE NOWAIT")
            .bind(app_id)
            .fetch_one(&mut *owner_review)
            .await
            .unwrap();
        sqlx::query("UPDATE team_user SET team_role='member' WHERE team_id=$1 AND user_id=$2")
            .bind(id)
            .bind(&outsider.user_id)
            .execute(&mut *owner_review)
            .await
            .unwrap();
        owner_review.commit().await.unwrap();
        assert_eq!(
            waiting_approval.await.unwrap().unwrap().status(),
            StatusCode::FORBIDDEN,
        );

        // Owner approves application -> 200 and application removed from pending list.
        let owner_approve = app
            .clone()
            .oneshot(
                HttpRequest::post(format!("/account/teams/{team_id}/applications/{app_id}"))
                    .header("authorization", "Bearer owner")
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "decision": "approve" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(owner_approve.status(), StatusCode::OK);
        let after_approve: TeamWorkspaceSnapshot =
            serde_json::from_value(read_json(owner_approve).await).unwrap();
        assert!(after_approve.applications.is_empty());

        // Owner updates storage contribution -> reflects in GET /account/storage.
        let contrib_resp = app
            .clone()
            .oneshot(
                HttpRequest::put("/account/storage/contribution")
                    .header("authorization", "Bearer owner")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "consented_cap_bytes": 50_000_000_000i64,
                            "team_id": team_id
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(contrib_resp.status(), StatusCode::OK);
        let st_contrib: StoragePersonalSnapshot =
            serde_json::from_value(read_json(contrib_resp).await).unwrap();
        assert_eq!(st_contrib.consented_cap_bytes, 50_000_000_000);

        owner.cleanup(&pool).await;
        outsider.cleanup(&pool).await;
        applicant.cleanup(&pool).await;
    }

    #[tokio::test]
    async fn p2_3_create_team_skips_v2_invite_link_when_flag_disabled() {
        let Some(pool) = connect_test_db().await else {
            return;
        };

        let owner = AccountFixture::seed(&pool, "tmv2off").await;
        let mut flags = RoxAccountFlags::all_enabled();
        flags.team_invites_v2_enabled = false;
        let app = build_app_with_flags(pool.clone(), &[("owner", &owner)], Some(false), flags);

        let team_handle = format!("teamnv{}", &owner.account_id.simple().to_string()[..8]);
        let create_resp = app
            .oneshot(
                HttpRequest::post("/account/teams")
                    .header("authorization", "Bearer owner")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "name": "No V2 Invite Team", "handle": team_handle }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create_resp.status(), StatusCode::CREATED);
        let created: TeamWorkspaceSnapshot =
            serde_json::from_value(read_json(create_resp).await).unwrap();
        assert_eq!(created.viewer_role, TeamViewerRole::Owner);
        assert!(
            created.invite_code.is_empty(),
            "team created while ROX_FLAG_TEAM_INVITES_V2 is disabled must not expose a v2 invite code"
        );

        let team_id = Uuid::parse_str(&created.team_id).expect("valid team id");
        let v2_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*)::bigint FROM team_invite_links_v2 WHERE team_id = $1",
        )
        .bind(team_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(
            v2_count, 0,
            "create_team must not insert a team_invite_links_v2 row when flag is disabled"
        );

        owner.cleanup(&pool).await;
    }

    #[tokio::test]
    async fn p2_3_create_team_fails_closed_503_when_v2_enabled_but_keyring_unconfigured() {
        let Some(pool) = connect_test_db().await else {
            return;
        };

        let owner = AccountFixture::seed(&pool, "tmv2nokey").await;
        let mut tokens = HashMap::new();
        let mut accounts = HashMap::new();
        tokens.insert("owner".to_owned(), owner.email.clone());
        accounts.insert(owner.user_id.clone(), owner.account_id);

        let mut state = AccountCabinetState::new(
            pool.clone(),
            RoxAuthorizationState::new(Arc::new(TestAuthService::new(tokens))),
            Arc::new(MapAccountResolver { accounts }),
        );
        state.invite_keyring = None;
        state.diagnostic_dry_run_override = Some(false);
        state.flags_override = Some(RoxAccountFlags::all_enabled());
        let app = router_with_state(state);

        let team_handle = format!("teamnk{}", &owner.account_id.simple().to_string()[..8]);
        let create_resp = app
            .oneshot(
                HttpRequest::post("/account/teams")
                    .header("authorization", "Bearer owner")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "name": "Missing Keyring Team", "handle": team_handle })
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create_resp.status(), StatusCode::SERVICE_UNAVAILABLE);
        let body = read_json(create_resp).await;
        assert_eq!(body["code"], "invite_keyring_unconfigured");

        owner.cleanup(&pool).await;
    }
}

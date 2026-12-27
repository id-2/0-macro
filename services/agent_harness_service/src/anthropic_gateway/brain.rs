//! Agent teammates' brains call the gateway with the agent's own Macro API
//! key under `/brain/anthropic/*`; usage is billed to the agent's creator,
//! kept per agent.

use std::{future::Future, pin::Pin, sync::Arc};

use agent_credentials::AgentCreators;
use agent_credentials::rollout::PgAgentCreators;
use ai_usage_core::AiFeature;
use axum::http::{
    HeaderMap, HeaderValue, StatusCode,
    header::{HeaderName, RETRY_AFTER},
};
use axum::response::Response;
use axum_extra::headers::{Authorization, HeaderMapExt, authorization::Bearer};
use computer_screen_core::service::Hold;
use feature_flags_core::FeatureFlags;
use {ai_billing_core::AiAdmissionService, ai_billing_core::DenyReason};
use {brain_gateway_core::rejection::REFUSAL_HEADER, brain_gateway_core::rejection::RefusalCode};

use bot_id::BotId;
use futures::future::BoxFuture;
use rox_user_id::user_id::RoxUserIdStr;
use scheduled_action_core::sponsorship::{
    BindingSigner, ScheduledSponsorshipGate, SponsoredRun, SponsoredRuns, SponsorshipDenied,
    SponsorshipPauseReason,
};
use sqlx::PgPool;
use user_api_key_outbound::pg_user_api_keys_repo::PgUserApiKeysRepo;
use uuid::Uuid;
use {user_api_key_core::models::UserApiKey, user_api_key_core::ports::UserApiKeysRepo};

/// An authenticated agent teammate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BrainCaller {
    /// The agent account the key belongs to.
    pub(crate) user_id: RoxUserIdStr<'static>,
    /// The agent's team.
    pub(crate) team_id: Uuid,
    /// Who its model calls are billed to, as their own AI usage: its creator,
    /// or its team's owner when the creator's account is gone (as the
    /// rollout follows, `agent_credentials::rollout`). This is the consented
    /// background sponsor (R25); a proven manual initiator from
    /// [`BrainExecutionIdentity`] bills instead (R24).
    pub(crate) payer: RoxUserIdStr<'static>,
}

/// Proven execution identity a scheduler-provisioned brain call carries.
///
/// A bare agent key proves the agent, never who sent the turn: the default
/// is no proven initiator and no sponsorship binding, which bills the
/// consented sponsor ([`BrainCaller::payer`], R25). The scheduler's
/// composition root overrides
/// [`BrainAuthenticator::execution_identity`] for runs it started under a
/// confirmed sponsorship, binding the call to the immutable terms version
/// and the active membership generation (R26). Personal-provider-keyed work
/// carries no Rox payer at all: it is admitted and metered at the model
/// router, hits neither Rox balance, and never falls back to the shared
/// server key when the personal key is missing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct BrainExecutionIdentity {
    /// The manual initiator the call runs for, when the scheduler proved one.
    pub(crate) initiator: Option<RoxUserIdStr<'static>>,
    /// Immutable sponsorship terms version the run was authorized under.
    pub(crate) terms_version: Option<i64>,
    /// Active `owner_team_membership_history` generation at authorization.
    pub(crate) membership_generation: Option<i64>,
    /// Confirmed sponsorship grant the run executes under, when scheduled.
    pub(crate) sponsorship: Option<scheduled_action_core::sponsorship::SponsorshipGrant>,
}

impl BrainExecutionIdentity {
    /// Who the call is admitted and billed against: the proven manual
    /// initiator (R24), else the consented background sponsor (R25).
    pub(crate) fn executive_payer<'a>(
        &'a self,
        sponsor: &'a RoxUserIdStr<'static>,
    ) -> &'a RoxUserIdStr<'static> {
        self.initiator.as_ref().unwrap_or(sponsor)
    }
}

/// Why a brain could not be let through.
#[derive(Debug, thiserror::Error)]
pub(crate) enum BrainLookupError {
    /// The lookup failed.
    #[error("brain lookup failed: {0:?}")]
    Failed(rootcause::Report),
    /// A person still drives the agent's computer after the hold's bound;
    /// the brain retries after `retry_after`.
    #[error("a person is driving the agent's computer")]
    Held { retry_after: std::time::Duration },
}

impl From<rootcause::Report> for BrainLookupError {
    fn from(report: rootcause::Report) -> Self {
        Self::Failed(report)
    }
}

/// A boxed lookup, so the gateway can hold any authenticator.
pub(crate) type BrainLookup<'a> =
    Pin<Box<dyn Future<Output = Result<Option<BrainCaller>, BrainLookupError>> + Send + 'a>>;

/// Resolves a presented key to an agent teammate.
pub(crate) trait BrainAuthenticator: Send + Sync + 'static {
    /// The agent teammate a live key belongs to; `None` for any other key.
    fn authenticate<'a>(&'a self, key: &'a str) -> BrainLookup<'a>;

    /// Proven execution identity for `caller`, when the scheduler bound one
    /// to the run behind this call (manual initiator and/or confirmed
    /// sponsorship terms plus membership generation). The default is none:
    /// a bare key proves the agent, never who sent the turn, so the call
    /// bills the consented sponsor. Never falls back to a shared key.
    fn execution_identity<'a>(
        &'a self,
        _caller: &'a BrainCaller,
    ) -> Pin<Box<dyn Future<Output = Option<BrainExecutionIdentity>> + Send + 'a>> {
        Box::pin(async { None })
    }
}

/// How long a brain request waits for a person to hand the agent's computer
/// back before it is answered 503 with `Retry-After`.
pub(crate) const HOLD_BOUND: std::time::Duration = std::time::Duration::from_secs(5 * 60);
/// What a held brain is told to wait before retrying.
pub(crate) const HELD_RETRY_AFTER: std::time::Duration = std::time::Duration::from_secs(10);

/// Holds the `/brain/*` requests that drive an agent's computer (CAPTCHA
/// solving and its model) while a person drives it: wraps the authenticator
/// those routes use. Replies, calls and the rest of the agent keep running;
/// its runtime refuses computer use meanwhile (`guest_screen.rs`). Keyed by
/// the agent's user id.
/// A shutdown answers held requests at once, with the same `Retry-After`:
/// a deploy stops sooner than the hold's bound.
pub(crate) struct HeldBrains {
    inner: Arc<dyn BrainAuthenticator>,
    screens: Arc<crate::computers::screen::Screens>,
    shutdown: tokio_util::sync::CancellationToken,
}

impl HeldBrains {
    pub(crate) fn new(
        inner: Arc<dyn BrainAuthenticator>,
        screens: Arc<crate::computers::screen::Screens>,
        shutdown: tokio_util::sync::CancellationToken,
    ) -> Self {
        Self {
            inner,
            screens,
            shutdown,
        }
    }
}

impl BrainAuthenticator for HeldBrains {
    fn execution_identity<'a>(
        &'a self,
        caller: &'a BrainCaller,
    ) -> Pin<Box<dyn Future<Output = Option<BrainExecutionIdentity>> + Send + 'a>> {
        // A hold never changes who pays: delegate, so a scheduler-provided
        // sponsorship binding survives a person driving the agent's computer.
        self.inner.execution_identity(caller)
    }

    fn authenticate<'a>(&'a self, key: &'a str) -> BrainLookup<'a> {
        Box::pin(async move {
            let Some(caller) = self.inner.authenticate(key).await? else {
                return Ok(None);
            };
            let held = tokio::select! {
                held = self.screens.hold_agent(&caller.user_id, HOLD_BOUND) => held,
                () = self.shutdown.cancelled() => Ok(Hold::TimedOut),
            };
            match held.map_err(|error| rootcause::report!("{error:?}"))? {
                Hold::Free | Hold::Released { .. } => Ok(Some(caller)),
                Hold::TimedOut => Err(BrainLookupError::Held {
                    retry_after: HELD_RETRY_AFTER,
                }),
            }
        })
    }
}

type Evaluate =
    dyn Fn(RoxUserIdStr<'static>) -> Pin<Box<dyn Future<Output = bool> + Send>> + Send + Sync;

/// `enable-agent-teammates` for the agent's creator
/// ([`agent_credentials::rollout`]): a product capability. A known agent
/// teammate is served unless the provider answers `false` for its creator.
/// No provider, a failed load and a missing key all serve it; an agent with
/// no creator or team owner is refused. [`Default`] wires no agent directory
/// and refuses everyone.
#[derive(Clone, Default)]
pub(crate) struct BrainRollout {
    evaluate: Option<Arc<Evaluate>>,
}

impl BrainRollout {
    #[cfg(test)]
    pub(crate) fn new<Creators, Flags>(creators: Creators, flags: Flags) -> Self
    where
        Creators: AgentCreators + 'static,
        Flags: FeatureFlags + 'static,
    {
        Self::with_provider(creators, Some(flags))
    }

    /// Compose with the service's flag provider, when it has one.
    pub(crate) fn with_provider<Creators, Flags>(creators: Creators, flags: Option<Flags>) -> Self
    where
        Creators: AgentCreators + 'static,
        Flags: FeatureFlags + 'static,
    {
        let creators = Arc::new(creators);
        let flags = flags.map(Arc::new);
        Self {
            evaluate: Some(Arc::new(move |agent| {
                let creators = Arc::clone(&creators);
                let flags = flags.clone();
                Box::pin(async move {
                    agent_credentials::agent_teammates_enabled(
                        creators.as_ref(),
                        flags.as_deref(),
                        &agent,
                    )
                    .await
                })
            })),
        }
    }

    /// Every agent is enabled: only `brain_bench`, which has no flags.
    #[cfg(feature = "brain-bench")]
    pub(crate) fn always_on() -> Self {
        Self {
            evaluate: Some(Arc::new(|_| Box::pin(async { true }))),
        }
    }

    pub(crate) async fn enabled(&self, agent: &RoxUserIdStr<'static>) -> bool {
        let Some(evaluate) = &self.evaluate else {
            return false;
        };
        evaluate(agent.clone()).await
    }
}

/// What the brain routes outside `/brain/anthropic` check before serving an
/// agent: its key, `enable-agent-teammates` for its creator, and admission to
/// spend Macro credits, whose refusal for credits pauses the teammate.
#[derive(Clone)]
pub(crate) struct BrainAccess {
    pub(crate) brains: Arc<dyn BrainAuthenticator>,
    pub(crate) rollout: BrainRollout,
    pub(crate) admission: Arc<dyn AiAdmissionService>,
    pub(crate) credit_pauses: Arc<dyn crate::teammates::CreditPauseRecorder>,
}

/// Why [`BrainAccess::authorize`] turned an agent away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BrainRefusal {
    /// No key, or not a live agent's: 401.
    Unauthenticated,
    /// Agent teammates are off for it: 403.
    Forbidden,
    /// Its payer is out of AI credits: 403, coded `out_of_ai_credits`.
    OutOfAiCredits(DenyReason),
    /// A lookup failed: 503.
    Unavailable,
    /// A person drives the agent's computer past the hold's bound: 503, to
    /// retry after `retry_after`.
    Held { retry_after: std::time::Duration },
}

impl BrainRefusal {
    pub(crate) fn status(self) -> StatusCode {
        match self {
            Self::Unauthenticated => StatusCode::UNAUTHORIZED,
            Self::Forbidden | Self::OutOfAiCredits(_) => StatusCode::FORBIDDEN,
            Self::Unavailable | Self::Held { .. } => StatusCode::SERVICE_UNAVAILABLE,
        }
    }

    /// The message of an out-of-credits refusal: the stable code first, so
    /// a runtime matches it, never the words.
    pub(crate) fn out_of_credits_message(reason: DenyReason) -> String {
        RefusalCode::OutOfAiCredits.message(reason.message())
    }

    /// Adds `Retry-After` when the agent is held, and the refusal's code
    /// header when its payer is out of credits.
    pub(crate) fn with_headers(self, mut response: Response) -> Response {
        match self {
            Self::Held { retry_after } => {
                response
                    .headers_mut()
                    .insert(RETRY_AFTER, HeaderValue::from(retry_after.as_secs()));
            }
            Self::OutOfAiCredits(_) => {
                response.headers_mut().insert(
                    HeaderName::from_static(REFUSAL_HEADER),
                    HeaderValue::from_static(RefusalCode::OutOfAiCredits.as_str()),
                );
            }
            Self::Unauthenticated | Self::Forbidden | Self::Unavailable => {}
        }
        response
    }
}

impl BrainAccess {
    /// The agent behind the bearer key. These routes drive the computer: the
    /// authenticator is wrapped by [`HeldBrains`], so a take-over holds them.
    pub(crate) async fn authorize(&self, headers: &HeaderMap) -> Result<BrainCaller, BrainRefusal> {
        let bearer = headers
            .typed_get::<Authorization<Bearer>>()
            .ok_or(BrainRefusal::Unauthenticated)?;
        self.authorize_key(bearer.token()).await
    }

    /// The agent `key` belongs to, checked as [`Self::authorize`] checks a
    /// bearer key.
    pub(crate) async fn authorize_key(&self, key: &str) -> Result<BrainCaller, BrainRefusal> {
        Ok(self.authorize_key_with_identity(key).await?.0)
    }

    /// The agent `key` belongs to, plus the proven execution identity bound
    /// to the run behind this call, if the scheduler provided one.
    pub(crate) async fn authorize_with_identity(
        &self,
        headers: &HeaderMap,
    ) -> Result<(BrainCaller, Option<BrainExecutionIdentity>), BrainRefusal> {
        let bearer = headers
            .typed_get::<Authorization<Bearer>>()
            .ok_or(BrainRefusal::Unauthenticated)?;
        self.authorize_key_with_identity(bearer.token()).await
    }

    /// The agent `key` belongs to, plus the proven execution identity bound
    /// to the run behind this call, if the scheduler provided one.
    pub(crate) async fn authorize_key_with_identity(
        &self,
        key: &str,
    ) -> Result<(BrainCaller, Option<BrainExecutionIdentity>), BrainRefusal> {
        let brain = self
            .brains
            .authenticate(key)
            .await
            .map_err(|error| match error {
                BrainLookupError::Held { retry_after } => BrainRefusal::Held { retry_after },
                BrainLookupError::Failed(report) => {
                    tracing::error!(error = ?report, "could not authenticate a brain");
                    BrainRefusal::Unavailable
                }
            })?
            .ok_or(BrainRefusal::Unauthenticated)?;
        if !self.rollout.enabled(&brain.user_id).await {
            return Err(BrainRefusal::Forbidden);
        }
        // R24/R25: whoever the scheduler proved sent this turn pays — the
        // manual initiator when proven, else the consented background
        // sponsor. Re-checked on every call: revocation between calls stops
        // the next one, and there is no shared-key fallback.
        let identity = self.brains.execution_identity(&brain).await;
        let payer = identity
            .as_ref()
            .map(|identity| identity.executive_payer(&brain.payer).clone())
            .unwrap_or_else(|| brain.payer.clone());

        if let Err(error) = self.admission.admit(&payer, AiFeature::AgentSession).await {
            return Err(
                match crate::teammates::refused_for_credits(
                    self.credit_pauses.as_ref(),
                    &brain.user_id,
                    &payer,
                    error,
                )
                .await
                {
                    Some(reason) => BrainRefusal::OutOfAiCredits(reason),
                    None => BrainRefusal::Unavailable,
                },
            );
        }
        Ok((brain, identity))
    }
}

/// The bots an agent teammate's brain serves the runs of: those bound to a
/// harness on its computer.
pub(crate) trait AgentBots: Send + Sync + 'static {
    /// Every bot whose runs `agent`'s brain serves.
    fn bots_of<'a>(
        &'a self,
        agent: &'a RoxUserIdStr<'static>,
    ) -> BoxFuture<'a, anyhow::Result<Vec<BotId>>>;
}

/// [`AgentBots`] from the computer the agent runs on (`hosted_runtime`), the
/// harness on that computer, and the bots bound to the harness. Deleted
/// harnesses and bots still count: a sponsored run open for one of them
/// still refuses the agent's unbound calls.
pub(crate) struct PgAgentBots {
    pool: PgPool,
}

impl PgAgentBots {
    pub(crate) fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl AgentBots for PgAgentBots {
    fn bots_of<'a>(
        &'a self,
        agent: &'a RoxUserIdStr<'static>,
    ) -> BoxFuture<'a, anyhow::Result<Vec<BotId>>> {
        Box::pin(async move {
            let bots: Vec<Uuid> = sqlx::query_scalar(
                r#"SELECT config.bot_id
                   FROM hosted_runtime computer
                   JOIN harnesses harness ON harness.computer_id = computer.id
                   JOIN agent_configs config ON config.harness_id = harness.id
                   WHERE computer.agent_user_id = $1"#,
            )
            .bind(agent.as_ref())
            .fetch_all(&self.pool)
            .await?;
            Ok(bots.into_iter().map(BotId::new_from_uuid).collect())
        })
    }
}

/// Why a brain call was refused for a sponsored scheduled run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BindingRefusal {
    /// A binding that is forged, expired, another agent's or a closed
    /// run's, or none while the agent's sponsored run is open: 403.
    Refused(&'static str),
    /// The schedule's live consent no longer holds for the run: 403.
    Denied(SponsorshipPauseReason),
    /// A lookup failed: 503.
    Unavailable,
}

/// A brain call of an agent with an open sponsored run, without a binding.
const UNBOUND_DURING_SPONSORED_RUN: &str = "this agent is running a sponsored scheduled step: its brain calls must carry that run's binding";
/// A binding that does not verify, or names another agent's or a closed run.
const INVALID_BINDING: &str = "the sponsorship binding is not valid for this agent's open run";
/// A binding on a route that cannot hold and bill a sponsored run's payer.
const BOUND_ON_UNSPONSORABLE_ROUTE: &str =
    "a sponsored scheduled run's brain calls are served only on the Anthropic brain route";

/// Open sponsored runs of the bots an agent teammate's brain serves.
#[derive(Clone)]
pub(crate) struct SponsoredBrains {
    pub(crate) runs: Arc<dyn SponsoredRuns>,
    pub(crate) bots: Arc<dyn AgentBots>,
}

impl SponsoredBrains {
    async fn bots(&self, agent: &RoxUserIdStr<'static>) -> Result<Vec<BotId>, BindingRefusal> {
        self.bots.bots_of(agent).await.map_err(|error| {
            tracing::error!(error = ?error, "could not read the agent's bots");
            BindingRefusal::Unavailable
        })
    }

    async fn open_run(&self, bots: &[BotId]) -> Result<Option<SponsoredRun>, BindingRefusal> {
        for bot in bots {
            let run = self.runs.open_for_bot(*bot).await.map_err(|error| {
                tracing::error!(error = ?error, "could not read open sponsored runs");
                BindingRefusal::Unavailable
            })?;
            if run.is_some() {
                return Ok(run);
            }
        }
        Ok(None)
    }

    /// For brain routes that cannot hold and bill a sponsored run's payer:
    /// refuses a call carrying a binding, and an unbound call while one of
    /// the agent's bots has an open sponsored run. Neither falls back to the
    /// creator.
    pub(crate) async fn refuse_sponsored(
        &self,
        agent: &RoxUserIdStr<'static>,
        binding: Option<&str>,
    ) -> Result<(), BindingRefusal> {
        if binding.is_some() {
            return Err(BindingRefusal::Refused(BOUND_ON_UNSPONSORABLE_ROUTE));
        }
        let bots = self.bots(agent).await?;
        match self.open_run(&bots).await? {
            Some(_) => Err(BindingRefusal::Refused(UNBOUND_DURING_SPONSORED_RUN)),
            None => Ok(()),
        }
    }
}

/// Binds brain calls to the sponsored scheduled runs they belong to, on the
/// route that holds and bills a sponsored run's payer.
#[derive(Clone)]
pub(crate) struct SponsorshipBindings {
    pub(crate) brains: SponsoredBrains,
    pub(crate) signer: BindingSigner,
    /// Re-checks the schedule's live consent, terms and membership, pausing
    /// it on failure.
    pub(crate) gate: Arc<dyn ScheduledSponsorshipGate>,
}

impl SponsorshipBindings {
    /// The execution identity a call's `binding` proves: the schedule's
    /// payer under its live grant. `None` for an unbound call of an agent
    /// with no open sponsored run, which keeps its usual payer. Refused: a
    /// binding that is forged, expired, another agent's, a closed run's or
    /// whose schedule's live consent no longer matches the run, and an
    /// unbound call while the agent's sponsored run is open.
    pub(crate) async fn bind(
        &self,
        caller: &BrainCaller,
        binding: Option<&str>,
    ) -> Result<Option<BrainExecutionIdentity>, BindingRefusal> {
        let Some(binding) = binding else {
            let bots = self.brains.bots(&caller.user_id).await?;
            return match self.brains.open_run(&bots).await? {
                Some(_) => Err(BindingRefusal::Refused(UNBOUND_DURING_SPONSORED_RUN)),
                None => Ok(None),
            };
        };
        let claims = self
            .signer
            .verify(binding)
            .map_err(|_| BindingRefusal::Refused(INVALID_BINDING))?;
        if !self
            .brains
            .bots(&caller.user_id)
            .await?
            .contains(&claims.bot_id)
        {
            return Err(BindingRefusal::Refused(INVALID_BINDING));
        }
        let run = self
            .brains
            .runs
            .get(claims.run_id)
            .await
            .map_err(|error| {
                tracing::error!(error = ?error, "could not read the sponsored run");
                BindingRefusal::Unavailable
            })?
            .ok_or(BindingRefusal::Refused(INVALID_BINDING))?;
        if run.bot_id != claims.bot_id || run.expires_at <= chrono::Utc::now() {
            return Err(BindingRefusal::Refused(INVALID_BINDING));
        }
        let grant = match self
            .gate
            .authorize_queued_action_id(run.scheduled_action_id)
            .await
        {
            Ok(Some(grant)) => grant,
            Ok(None) => {
                return Err(BindingRefusal::Denied(
                    SponsorshipPauseReason::MissingConsent,
                ));
            }
            Err(error) => {
                return Err(match error.downcast_ref::<SponsorshipDenied>() {
                    Some(denied) => BindingRefusal::Denied(denied.reason),
                    None => {
                        tracing::error!(error = ?error, "could not re-check sponsorship consent");
                        BindingRefusal::Unavailable
                    }
                });
            }
        };
        if grant.terms_version != run.terms_version {
            return Err(BindingRefusal::Denied(SponsorshipPauseReason::ScopeChanged));
        }
        if grant.membership_generation != run.membership_generation {
            return Err(BindingRefusal::Denied(
                SponsorshipPauseReason::MembershipChanged,
            ));
        }
        if grant.payer_user_id.as_ref() != run.payer {
            return Err(BindingRefusal::Denied(
                SponsorshipPauseReason::PayerUnavailable,
            ));
        }
        Ok(Some(BrainExecutionIdentity {
            initiator: Some(grant.payer_user_id.clone()),
            terms_version: Some(grant.terms_version),
            membership_generation: Some(grant.membership_generation),
            sponsorship: Some(grant),
        }))
    }
}

/// Keys from `user_api_key`; each agent's team and payer from
/// [`PgAgentCreators::seat_of`], the creator rule rollout answers to too.
///
/// The `payer` is the consented background sponsor (R25): a bare agent key
/// proves the agent, never who sent the turn, so no manual initiator is
/// claimed here (the default [`BrainAuthenticator::execution_identity`]
/// stays `None`). The scheduler's composition root binds proven initiators
/// and confirmed sponsorship terms plus the active membership generation to
/// the runs it starts; [`BrainAccess`] bills that identity when present.
pub(crate) struct PgBrainAuthenticator {
    keys: PgUserApiKeysRepo,
    seats: PgAgentCreators,
}

impl PgBrainAuthenticator {
    pub(crate) fn new(pool: PgPool) -> Self {
        Self {
            keys: PgUserApiKeysRepo::new(pool.clone()),
            seats: PgAgentCreators::new(pool),
        }
    }
}

impl BrainAuthenticator for PgBrainAuthenticator {
    fn authenticate<'a>(&'a self, key: &'a str) -> BrainLookup<'a> {
        Box::pin(async move {
            let Some(user_id) = self
                .keys
                .find_user_id_by_key(&UserApiKey::from_raw(key))
                .await
                .map_err(|error| rootcause::Report::new(error).into_dynamic())?
            else {
                return Ok(None);
            };
            let Some(seat) = self.seats.seat_of(&user_id).await? else {
                return Ok(None);
            };
            Ok(Some(BrainCaller {
                user_id,
                team_id: seat.team_id,
                payer: seat.creator,
            }))
        })
    }
}

#[cfg(test)]
mod test;

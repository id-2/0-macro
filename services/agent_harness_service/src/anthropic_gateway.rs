//! `/anthropic/v1/*`: the Anthropic Messages API for agent sessions on Macro credits.
//!
//! A runtime points its Anthropic base URL here and sends its session's egress
//! token: Claude Code on a Macro computer as `ANTHROPIC_AUTH_TOKEN` (a bearer),
//! opencode in a managed sandbox as its API key (`x-api-key`). The request is
//! forwarded unchanged with Macro's key; the response streams back unchanged
//! while its `usage` is read and recorded against the session owner. Only
//! sessions whose bot runs on a Macro computer, and the sandboxed coder's
//! sessions, are served: an external runtime holding a session token runs on
//! its own provider account. Every call, `count_tokens` included, is admitted
//! against its owner's allowance and holds one of the owner's few calls in
//! flight until its answer ends ([`limits`]); `count_tokens` is also paced.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use agent_loop::{ProviderSupport, WireProtocol};
use agent_egress_core::model::{SessionToken, is_macro_staff};
use axum::{
    Json, Router,
    body::{Body, Bytes, to_bytes},
    extract::{Request, State},
    http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{any, post},
};
use axum_extra::headers::{Authorization, HeaderMapExt, authorization::Bearer};
use bot_id::BotId;
use computer_id::ComputerId;
use futures::StreamExt;
use rox_user_id::user_id::RoxUserIdStr;
use scheduled_action_core::sponsorship::{
    ScheduledSponsorshipGate, SponsorshipDenied, SponsorshipGrant, SponsorshipPauseReason,
};
use tracing::{Instrument, Span, field::Empty};
use {
    agent_session_core::credentials::authenticate_session, agent_session_core::model::AgentSession,
    agent_session_core::model::PrompterKind, agent_session_core::ports::AgentSessionRepo,
};
use {ai_billing_core::AiAdmissionError, ai_billing_core::AiAdmissionService};
use {
    ai_usage_core::AiFeature,
    ai_usage_core::UsageContext,
    ai_usage_core::UsageRecorder,
    ai_usage_core::financial::{
        InvocationId, ProviderModel, RateSnapshot, RateVersion, TokenRates,
    },
    ai_usage_core::{ModelPricing, UsageRepo},
};
use {brain_gateway_core::rejection::REFUSAL_HEADER, brain_gateway_core::rejection::RefusalCode};

use held_send::{HeldSend, Settlement};
use limits::CallLimits;
use usage::{SseUsage, TokenUsage};

pub(crate) mod brain;
mod held_send;
mod limits;
pub(crate) mod screen_notices;
mod usage;

#[cfg(test)]
mod test;

/// Where requests go in deployed environments.
pub(super) const ANTHROPIC_API_URL: &str = "https://api.anthropic.com";

/// The gateway's closed model allowlist, for session requests.
#[derive(Clone, Copy)]
enum GatewayModel {
    Opus48,
    Sonnet46,
    Opus55,
    Opus5,
    Sonnet55,
    Sonnet5,
    Haiku45,
    /// Haiku 4.5 by its undated alias, as the managed sandbox's opencode
    /// names it.
    Haiku45Alias,
    Fable51,
}

const ALLOWED_MODELS: &[GatewayModel] = &[
    GatewayModel::Opus48,
    GatewayModel::Sonnet46,
    GatewayModel::Opus55,
    GatewayModel::Opus5,
    GatewayModel::Sonnet55,
    GatewayModel::Sonnet5,
    GatewayModel::Haiku45,
    GatewayModel::Haiku45Alias,
    GatewayModel::Fable51,
];

impl GatewayModel {
    fn parse(requested: &str) -> Result<Self, Rejection> {
        ALLOWED_MODELS
            .iter()
            .copied()
            .find(|model| model.request_id() == requested)
            .ok_or_else(|| Rejection::model_not_allowed(requested))
    }

    fn request_id(self) -> &'static str {
        match self {
            Self::Opus48 => "claude-opus-4-8",
            Self::Sonnet46 => "claude-sonnet-4-6",
            Self::Opus55 => "claude-opus-5-5",
            Self::Opus5 => "claude-opus-5",
            Self::Sonnet55 => "claude-sonnet-5-5",
            Self::Sonnet5 => "claude-sonnet-5",
            Self::Haiku45 => "claude-haiku-4-5-20251001",
            Self::Haiku45Alias => "claude-haiku-4-5",
            Self::Fable51 => "claude-fable-5-1",
        }
    }

    fn pricing_id(self) -> &'static str {
        match self {
            Self::Haiku45 | Self::Haiku45Alias => "claude-haiku-4-5",
            _ => self.request_id(),
        }
    }
}

/// Anthropic's own request size limit for the Messages API.
const MAX_REQUEST_BYTES: usize = 32 * 1024 * 1024;
/// Upper bound on a buffered non-streaming response.
const MAX_RESPONSE_BYTES: usize = 32 * 1024 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// How long a stream is still read, for its usage, after the caller hangs up.
const DRAIN_TIMEOUT: Duration = Duration::from_secs(10 * 60);
/// Chunks buffered between Anthropic and a slow caller.
const STREAM_BUFFER_CHUNKS: usize = 16;

/// Caller headers forwarded upstream. Everything else, including the
/// caller's credentials, is dropped.
const FORWARDED_REQUEST_HEADERS: &[&str] = &["anthropic-version", "anthropic-beta"];
/// Upstream headers returned to the caller.
const RETURNED_RESPONSE_HEADERS: &[&str] = &[
    "content-type",
    "cache-control",
    "request-id",
    "retry-after",
    "x-should-retry",
];

const MESSAGES_PATH: &str = "/v1/messages";
const COUNT_TOKENS_PATH: &str = "/v1/messages/count_tokens";

/// Which Macro computer serves a bot right now, if any.
pub(super) trait BotComputers: Send + Sync + 'static {
    fn computer_for(
        &self,
        bot: BotId,
    ) -> impl Future<Output = sqlx::Result<Option<ComputerId>>> + Send;
}

impl BotComputers for harnesses_outbound::pg_harness_repo::PgHarnessRepo {
    async fn computer_for(&self, bot: BotId) -> sqlx::Result<Option<ComputerId>> {
        self.computer_for_bot(bot).await
    }
}

/// Resolves immutable per-token rates for a model, in picodollars.
pub(super) trait GatewayPricing: Send + Sync + 'static {
    /// The rates for `model`, or `None` when no pricing is configured for it.
    fn token_rates<'a>(
        &'a self,
        model: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<Option<TokenRates>, String>> + Send + 'a>>;
}

impl GatewayPricing for ai_usage_outbound::pg_usage_repo::PgUsageRepo {
    fn token_rates<'a>(
        &'a self,
        model: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<Option<TokenRates>, String>> + Send + 'a>> {
        Box::pin(async move {
            let Some(pricing) = UsageRepo::get_pricing(self, model)
                .await
                .map_err(|error| format!("pricing lookup failed: {error}"))?
            else {
                return Ok(None);
            };
            let ModelPricing::Tokens {
                input,
                output,
                cache_read,
                cache_write,
            } = pricing
            else {
                return Err("model pricing is not per token".to_owned());
            };
            // The conservative token budget always includes both cache
            // dimensions, so an unpublished cache rate cannot be priced.
            let cache_read =
                cache_read.ok_or_else(|| "model pricing has no cache-read rate".to_owned())?;
            let cache_write =
                cache_write.ok_or_else(|| "model pricing has no cache-write rate".to_owned())?;
            let output = picodollars_per_token(output)?;
            Ok(Some(TokenRates {
                input: picodollars_per_token(input)?,
                output,
                cache_read: picodollars_per_token(cache_read)?,
                cache_write: picodollars_per_token(cache_write)?,
                reasoning: output,
            }))
        })
    }
}

/// Converts a per-million-token USD rate to picodollars per token, rounding up.
fn picodollars_per_token(usd_per_million: f32) -> Result<u64, String> {
    if !usd_per_million.is_finite() || usd_per_million < 0.0 {
        return Err("model pricing rate is negative or not finite".to_owned());
    }
    let picodollars = (f64::from(usd_per_million) * 1_000_000.0).ceil();
    if picodollars > u64::MAX as f64 {
        return Err("model pricing rate overflows".to_owned());
    }
    Ok(picodollars as u64)
}

/// The default gateway profiles: every allowed Anthropic model with its
/// reviewed input and output ceilings.
fn default_supports() -> Vec<ProviderSupport> {
    ALLOWED_MODELS
        .iter()
        .map(|model| ProviderSupport {
            model: ProviderModel::new("anthropic", model.pricing_id())
                .expect("gateway model ids are valid provider models"),
            protocol: WireProtocol::Anthropic,
            input_token_ceiling: 1_000_000,
            output_token_ceiling: 128_000,
            zero_usage_is_missing: false,
        })
        .collect()
}

/// Everything the gateway routes share.
pub(super) struct GatewayState<Sessions, Computers> {
    sessions: Arc<Sessions>,
    computers: Computers,
    admission: Arc<dyn AiAdmissionService>,
    recorder: Arc<dyn UsageRecorder>,
    client: reqwest::Client,
    upstream_url: String,
    /// `None` when the service has no Anthropic key; every request is refused.
    api_key: Option<HeaderValue>,
    /// Agent teammates' brains; `None` refuses every `/brain/anthropic` call.
    brains: Option<AnthropicBrains>,
    /// Screen take-over notices for agents' next brain request.
    screens: Option<Arc<crate::computers::screen::Screens>>,
    /// Enforces confirmed sponsorship for sponsored paid brain calls.
    sponsorship: Option<Arc<dyn ScheduledSponsorshipGate>>,
    /// Resolves the token rates sponsorship bounds are priced with.
    pricing: Option<Arc<dyn GatewayPricing>>,
    /// Verified provider profiles a sponsored request must match.
    supports: Vec<ProviderSupport>,
    /// Binds brain calls to the sponsored scheduled runs they belong to;
    /// `None` refuses every call carrying a binding.
    bindings: Option<brain::SponsorshipBindings>,
    /// Each owner's calls in flight and `count_tokens` pace.
    limits: CallLimits,
}

/// What serving agent teammates' brains under `/brain/anthropic` takes, all
/// of it.
pub(super) struct AnthropicBrains {
    /// Who a brain key belongs to.
    pub(super) authenticator: Arc<dyn brain::BrainAuthenticator>,
    /// Whether agent teammates are on for the calling agent.
    pub(super) rollout: brain::BrainRollout,
    /// Where each brain message is stamped on its wake, at its start and at
    /// the end of its answer, by the server's clock.
    pub(super) wakes: Arc<dyn crate::teammates::WakeStamper>,
    /// Where the answer's end stamp runs; shutdown waits for it.
    pub(super) tasks: tokio_util::task::TaskTracker,
    /// Where a brain message refused because the payer is out of AI credits
    /// pauses its teammate.
    pub(super) credit_pauses: Arc<dyn crate::teammates::CreditPauseRecorder>,
}

impl<Sessions, Computers> GatewayState<Sessions, Computers> {
    pub(super) fn new(
        sessions: Arc<Sessions>,
        computers: Computers,
        admission: Arc<dyn AiAdmissionService>,
        recorder: Arc<dyn UsageRecorder>,
        upstream_url: &str,
        api_key: &str,
    ) -> anyhow::Result<Self> {
        let api_key = match api_key.trim() {
            "" => None,
            key => {
                let mut value = HeaderValue::from_str(key)?;
                value.set_sensitive(true);
                Some(value)
            }
        };
        Ok(Self {
            sessions,
            computers,
            admission,
            recorder,
            client: reqwest::Client::builder()
                .connect_timeout(CONNECT_TIMEOUT)
                // A redirect would carry the key to another host, and a failed
                // connection to it would read as a request never sent.
                .redirect(reqwest::redirect::Policy::none())
                .build()?,
            upstream_url: upstream_url.trim_end_matches('/').to_owned(),
            api_key,
            brains: None,
            screens: None,
            sponsorship: None,
            pricing: None,
            supports: default_supports(),
            bindings: None,
            limits: CallLimits::default(),
        })
    }

    /// Verify brain calls' sponsorship bindings and refuse unbound calls of
    /// agents with an open sponsored run, before anything reaches the
    /// provider.
    pub(super) fn with_sponsorship_bindings(
        mut self,
        bindings: brain::SponsorshipBindings,
    ) -> Self {
        self.bindings = Some(bindings);
        self
    }

    /// Reserve a hold and price each sponsored paid brain call through `gate`.
    pub(super) fn with_sponsorship(
        mut self,
        gate: Arc<dyn ScheduledSponsorshipGate>,
        pricing: Arc<dyn GatewayPricing>,
    ) -> Self {
        self.sponsorship = Some(gate);
        self.pricing = Some(pricing);
        self
    }

    /// Override the verified provider profiles sponsored calls are bounded by.
    pub(super) fn with_supports(mut self, supports: Vec<ProviderSupport>) -> Self {
        self.supports = supports;
        self
    }

    /// Serve agent teammates' brains under `/brain/anthropic`, to agents with
    /// `enable-agent-teammates` on for their creator.
    pub(super) fn with_brains(mut self, brains: AnthropicBrains) -> Self {
        self.brains = Some(brains);
        self
    }

    /// Deliver screen take-over and hand-back notices with agents' brain
    /// messages.
    pub(super) fn with_screen_notices(
        mut self,
        screens: Arc<crate::computers::screen::Screens>,
    ) -> Self {
        self.screens = Some(screens);
        self
    }
}

/// Marks a request that came in under `/brain/anthropic`.
#[derive(Clone, Copy)]
struct BrainRoute;

/// The gateway's routes, mounted at the listener root.
pub(super) fn router<Sessions: AgentSessionRepo, Computers: BotComputers>(
    state: GatewayState<Sessions, Computers>,
) -> Router {
    Router::new()
        .route(
            "/anthropic/v1/messages",
            post(messages::<Sessions, Computers>),
        )
        .route(
            "/anthropic/v1/messages/count_tokens",
            post(count_tokens::<Sessions, Computers>),
        )
        .route("/anthropic/{*rest}", any(unsupported))
        .merge(
            Router::new()
                .route(
                    "/brain/anthropic/v1/messages",
                    post(messages::<Sessions, Computers>),
                )
                .route(
                    "/brain/anthropic/v1/messages/count_tokens",
                    post(count_tokens::<Sessions, Computers>),
                )
                .route("/brain/anthropic/{*rest}", any(unsupported))
                .layer(axum::Extension(BrainRoute)),
        )
        .with_state(Arc::new(state))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Endpoint {
    Messages,
    CountTokens,
}

impl Endpoint {
    fn path(self) -> &'static str {
        match self {
            Self::Messages => MESSAGES_PATH,
            Self::CountTokens => COUNT_TOKENS_PATH,
        }
    }
}

async fn messages<Sessions: AgentSessionRepo, Computers: BotComputers>(
    State(state): State<Arc<GatewayState<Sessions, Computers>>>,
    request: Request,
) -> Response {
    let span = tracing::info_span!(
        "anthropic_gateway.messages",
        agent.wake.id = Empty,
        agent.session.id = Empty,
        agent.bot.id = Empty,
        agent.harness = Empty,
        agent.user.id = Empty,
        agent.team.id = Empty,
        agent.computer.id = Empty,
        gen_ai.request.model = Empty,
        anthropic_gateway.stream = Empty,
        anthropic_gateway.outcome = Empty,
        anthropic_gateway.admission = Empty,
        anthropic_gateway.in_flight = Empty,
        http.response.status_code = Empty,
        gen_ai.usage.input_tokens = Empty,
        gen_ai.usage.output_tokens = Empty,
        anthropic_gateway.cache_read_tokens = Empty,
        anthropic_gateway.cache_write_tokens = Empty,
        billing.initiator.kind = Empty,
        billing.initiator.id = Empty,
        billing.entitlement = Empty,
        billing.payer.id = Empty,
        billing.settlement = Empty,
        sponsorship.action_id = Empty,
        sponsorship.terms_version = Empty,
        sponsorship.membership_generation = Empty,
        sponsorship.invocation_id = Empty,
        sponsorship.hold_id = Empty,
        sponsorship.hold_micro_usd = Empty,
        otel.status_code = Empty,
    );
    // The agent's wake sends its trace context, so the call is in the wake's trace.
    rox_tower_layers::adopt_remote_parent(&span, request.headers());
    respond(state, request, Endpoint::Messages, span).await
}

async fn count_tokens<Sessions: AgentSessionRepo, Computers: BotComputers>(
    State(state): State<Arc<GatewayState<Sessions, Computers>>>,
    request: Request,
) -> Response {
    let span = tracing::info_span!(
        "anthropic_gateway.count_tokens",
        agent.session.id = Empty,
        agent.bot.id = Empty,
        agent.harness = Empty,
        agent.user.id = Empty,
        agent.team.id = Empty,
        agent.computer.id = Empty,
        gen_ai.request.model = Empty,
        anthropic_gateway.outcome = Empty,
        anthropic_gateway.admission = Empty,
        billing.initiator.kind = Empty,
        billing.initiator.id = Empty,
        billing.entitlement = Empty,
        billing.payer.id = Empty,
        sponsorship.terms_version = Empty,
        sponsorship.membership_generation = Empty,
        anthropic_gateway.in_flight = Empty,
        http.response.status_code = Empty,
        otel.status_code = Empty,
    );
    // The agent's wake sends its trace context, so the call is in the wake's trace.
    rox_tower_layers::adopt_remote_parent(&span, request.headers());
    respond(state, request, Endpoint::CountTokens, span).await
}

async fn unsupported() -> Response {
    Rejection {
        status: StatusCode::NOT_FOUND,
        kind: "not_found_error",
        outcome: "unsupported_endpoint",
        retry_after_seconds: None,
        refusal: None,
        message: "Macro's Anthropic gateway serves only /v1/messages and /v1/messages/count_tokens"
            .into(),
    }
    .into_response()
}

async fn respond<Sessions: AgentSessionRepo, Computers: BotComputers>(
    state: Arc<GatewayState<Sessions, Computers>>,
    request: Request,
    endpoint: Endpoint,
    span: Span,
) -> Response {
    match forward(&state, request, endpoint, &span)
        .instrument(span.clone())
        .await
    {
        Ok(response) => response,
        Err(rejection) => {
            span.record("anthropic_gateway.outcome", rejection.outcome);
            span.record(
                "http.response.status_code",
                i64::from(rejection.status.as_u16()),
            );
            if rejection.status.is_server_error() {
                span.record("otel.status_code", "ERROR");
            }
            rejection.into_response()
        }
    }
}

/// The fields of a request body the gateway decides on.
#[derive(serde::Deserialize)]
struct RequestShape {
    model: String,
}

/// Who or what set a paid call off, which need not be who pays for it.
enum Initiator<'a> {
    /// The person a run or session proved sent this turn.
    User(&'a RoxUserIdStr<'static>),
    /// The sponsored schedule that started the run.
    Schedule(uuid::Uuid),
    /// The agent itself: a bare key never proves who sent the turn.
    Agent(&'a RoxUserIdStr<'static>),
    /// The session's owner, with no sender recorded for the turn.
    SessionOwner(&'a RoxUserIdStr<'static>),
}

impl Initiator<'_> {
    fn record_on(&self, span: &Span) {
        let (kind, id) = match self {
            Self::User(user) => ("user", agent_credentials::telemetry_id(user.as_ref())),
            Self::Schedule(action) => ("schedule", action.to_string()),
            Self::Agent(agent) => ("agent", agent_credentials::telemetry_id(agent.as_ref())),
            Self::SessionOwner(owner) => (
                "session_owner",
                agent_credentials::telemetry_id(owner.as_ref()),
            ),
        };
        span.record("billing.initiator.kind", kind);
        span.record("billing.initiator.id", id);
    }
}

async fn forward<Sessions: AgentSessionRepo, Computers: BotComputers>(
    state: &GatewayState<Sessions, Computers>,
    request: Request,
    endpoint: Endpoint,
    span: &Span,
) -> Result<Response, Rejection> {
    let (parts, body) = request.into_parts();
    let mut brain_agent = None;
    let mut wake_stamp = None;
    let mut sponsorship_grant: Option<SponsorshipGrant> = None;
    let (owner, entity) = if parts.extensions.get::<BrainRoute>().is_some() {
        let brains = state.brains.as_ref().ok_or(Rejection::NOT_CONFIGURED)?;
        let (brain, identity) = authenticate_brain(
            brains.authenticator.as_ref(),
            state.bindings.as_ref(),
            &parts.headers,
        )
        .await?;
        span.record(
            "agent.user.id",
            agent_credentials::telemetry_id(brain.user_id.as_ref()),
        );
        span.record("agent.team.id", tracing::field::display(brain.team_id));
        if !brains.rollout.enabled(&brain.user_id).await {
            return Err(Rejection::AGENT_TEAMMATES_OFF);
        }
        let wake = crate::teammates::named_wake(&parts.headers, chrono::Utc::now())
            .map_err(|_| Rejection::invalid_request(crate::teammates::BAD_WAKE))?;
        brain_agent = Some(brain.user_id.clone());
        if let (Endpoint::Messages, Some(wake)) = (endpoint, wake) {
            span.record("agent.wake.id", tracing::field::display(wake));
            wake_stamp = Some(teammate_billing_core::models::WakeStamp {
                wake,
                agent: brain.user_id.clone(),
                team_id: brain.team_id,
            });
        }
        // R24/R25: bill whoever the run proved sent this turn — the manual
        // initiator when proven, else the consented background sponsor —
        // kept per agent. Sponsorship terms and the active membership
        // generation ride the span for audit. No shared-key fallback: an
        // unknown key is refused before this point, and a missing server
        // key refuses every request below.
        let payer = identity
            .as_ref()
            .map(|identity| identity.executive_payer(&brain.payer).clone())
            .unwrap_or_else(|| brain.payer.clone());
        if let Some(terms) = identity
            .as_ref()
            .and_then(|identity| identity.terms_version)
        {
            span.record("sponsorship.terms_version", terms);
        }
        if let Some(generation) = identity
            .as_ref()
            .and_then(|identity| identity.membership_generation)
        {
            span.record("sponsorship.membership_generation", generation);
        }
        // A bound run's identity names the payer as its initiator; what set
        // the call off is the schedule.
        let (proven, sponsorship) = identity
            .map(|identity| (identity.initiator, identity.sponsorship))
            .unwrap_or_default();
        match (&sponsorship, &proven) {
            (Some(grant), _) => Initiator::Schedule(grant.job_id),
            (None, Some(user)) => Initiator::User(user),
            (None, None) => Initiator::Agent(&brain.user_id),
        }
        .record_on(span);
        sponsorship_grant = sponsorship;
        (payer, None)
    } else {
        let session = authenticate(state.sessions.as_ref(), &parts.headers).await?;
        span.record("agent.session.id", tracing::field::display(session.id));
        span.record("agent.bot.id", tracing::field::display(session.bot_id));
        span.record("agent.harness", session.harness.as_str());
        let session_owner = session
            .owner_user()
            .map_err(|_| Rejection::permission("this session's owner cannot spend Macro credits"))?
            .clone();
        // R24: bill the verified turn initiator when the harness recorded
        // one for this turn (a collaborator driving someone else's session,
        // or a bot acting for them), else the session owner. The harness
        // already admitted this turn under the same identity at dispatch;
        // this is the atomic per-request check before the paid send.
        let prompter = state
            .sessions
            .turn_prompter(session.id)
            .await
            .ok()
            .flatten()
            .and_then(|prompter| {
                (prompter.kind == PrompterKind::User)
                    .then(|| prompter.user)
                    .flatten()
            });
        match &prompter {
            Some(user) => Initiator::User(user),
            None => Initiator::SessionOwner(&session_owner),
        }
        .record_on(span);
        let owner = prompter.unwrap_or(session_owner);
        // The sandboxed coder runs in a sandbox Macro provisions, on Macro
        // credits, for Macro staff only: the harness refuses anyone else when
        // the session opens, and a token from a session opened before that
        // check is refused here. Otherwise the computer is the gate: the
        // rollout limits selling computers, not using them, so a teammate
        // outside it, or anyone once it is off, still runs Claude on a team
        // computer.
        if in_a_macro_sandbox(&session) {
            if !is_macro_staff(&owner) {
                return Err(Rejection::SANDBOX_OUTSIDE_STAFF);
            }
        } else {
            let computer = state
                .computers
                .computer_for(session.bot_id)
                .await
                .inspect_err(
                    |error| tracing::warn!(error = ?error, "session computer lookup failed"),
                )
                .map_err(|_| Rejection::NOT_ON_A_COMPUTER)?
                .ok_or(Rejection::NOT_ON_A_COMPUTER)?;
            span.record("agent.computer.id", tracing::field::display(computer));
        }
        (owner, Some(session.id.as_uuid()))
    };

    span.record(
        "billing.payer.id",
        agent_credentials::telemetry_id(owner.as_ref()),
    );
    span.record(
        "billing.entitlement",
        if sponsorship_grant.is_some() {
            "sponsorship"
        } else {
            "credits"
        },
    );

    let mut body = to_bytes(body, MAX_REQUEST_BYTES)
        .await
        .map_err(|_| Rejection::invalid_request("request body is unreadable or too large"))?;
    let shape: RequestShape = serde_json::from_slice(&body).map_err(|_| {
        Rejection::invalid_request("request body must be a JSON object with a `model`")
    })?;
    let model = GatewayModel::parse(&shape.model)?;
    span.record("gen_ai.request.model", model.request_id());

    let api_key = state.api_key.as_ref().ok_or(Rejection::NOT_CONFIGURED)?;
    // Held until the answer ends: usage is recorded only then, so every call
    // in flight passes admission against the same unspent allowance.
    let slot = state
        .limits
        .start(&owner)
        .ok_or(Rejection::TOO_MANY_IN_FLIGHT)?;
    span.record("anthropic_gateway.in_flight", slot.held);
    // `count_tokens` records no usage but spends Macro's rate limit: it is
    // admitted like a message.
    if let Err(error) = state.admission.admit(&owner, AiFeature::AgentSession).await {
        span.record("anthropic_gateway.admission", "denied");
        // A teammate refused for credits is paused, and told so by code.
        return Err(match (&state.brains, &brain_agent) {
            (Some(brains), Some(agent)) => {
                match crate::teammates::refused_for_credits(
                    brains.credit_pauses.as_ref(),
                    agent,
                    &owner,
                    error,
                )
                .await
                {
                    Some(reason) => Rejection::out_of_credits(reason),
                    None => Rejection::from_admission(error),
                }
            }
            _ => Rejection::from_admission(error),
        });
    }
    span.record("anthropic_gateway.admission", "accepted");
    // Paced last, so a call refused above spends none of the pace.
    if endpoint == Endpoint::CountTokens {
        state
            .limits
            .pace_count_tokens(&owner)
            .map_err(Rejection::count_tokens_paced)?;
    }
    // The call's start; its answer's end is stamped when its meter drops.
    let wake = match (&state.brains, wake_stamp) {
        (Some(brains), Some(stamp)) => {
            brains.wakes.stamp(stamp.clone()).await;
            Some(EndStamp {
                wakes: Arc::clone(&brains.wakes),
                stamp,
                tasks: brains.tasks.clone(),
            })
        }
        _ => None,
    };

    // A sponsored brain call reserves its conservative upper bound before
    // screen notices are claimed or anything reaches the provider. No path
    // below may send without a hold; any failure refuses before upstream.
    let mut held = None;
    if endpoint == Endpoint::Messages
        && let Some(grant) = sponsorship_grant
    {
        let brains = state
            .brains
            .as_ref()
            .ok_or(Rejection::SPONSORSHIP_UNAVAILABLE)?;
        let gate = state
            .sponsorship
            .as_ref()
            .ok_or(Rejection::SPONSORSHIP_UNAVAILABLE)?;
        let pricing = state
            .pricing
            .as_ref()
            .ok_or(Rejection::SPONSORSHIP_UNAVAILABLE)?;
        let mut value: serde_json::Value = serde_json::from_slice(&body).map_err(|_| {
            Rejection::invalid_request("request body must be a JSON object with a `model`")
        })?;
        let provider_model = ProviderModel::new("anthropic", model.pricing_id())
            .map_err(|_| Rejection::SPONSORSHIP_UNPRICEABLE)?;
        let support = state
            .supports
            .iter()
            .find(|support| {
                support.model == provider_model && support.protocol == WireProtocol::Anthropic
            })
            .ok_or(Rejection::SPONSORSHIP_UNPRICEABLE)?;
        let budget = support.constrain(&mut value).map_err(|error| {
            tracing::warn!(
                error = ?error,
                model = model.request_id(),
                "sponsored request cannot be bounded"
            );
            Rejection::sponsorship_unsupported(error.to_string())
        })?;
        let rates = pricing
            .token_rates(model.pricing_id())
            .await
            .map_err(|error| {
                tracing::warn!(
                    error,
                    model = model.pricing_id(),
                    "could not resolve sponsored token rates"
                );
                Rejection::SPONSORSHIP_UNPRICEABLE
            })?
            .ok_or(Rejection::SPONSORSHIP_UNPRICEABLE)?;
        let now = chrono::Utc::now();
        let snapshot = RateSnapshot {
            version: RateVersion::new(),
            model: provider_model,
            effective_at: now,
            tokens: rates,
        };
        let priced = snapshot.tokens.price(budget).map_err(|error| {
            tracing::warn!(
                error = ?error,
                model = model.pricing_id(),
                "sponsored token bound could not be priced"
            );
            Rejection::SPONSORSHIP_UNPRICEABLE
        })?;
        let amount_micro_usd = picodollars_to_micro_usd_ceil(priced.units())
            .ok_or(Rejection::SPONSORSHIP_UNPRICEABLE)?;
        let request = scheduled_action_core::sponsorship::SponsorshipHoldRequest {
            action_id: grant.job_id,
            terms_version: grant.terms_version,
            invocation_id: InvocationId::new().as_uuid(),
            amount_micro_usd,
            expires_at: now + chrono::Duration::minutes(15),
        };
        // Serialize before reserving so no fallible step remains between a
        // reserved hold and the send or its proven-unsent release.
        let rewritten =
            serde_json::to_vec(&value).map_err(|_| Rejection::SPONSORSHIP_UNPRICEABLE)?;
        let reserved = HeldSend::reserve(
            Arc::clone(gate),
            grant,
            request,
            brains.tasks.clone(),
            span.clone(),
        )
        .await
        .map_err(|error| {
            tracing::warn!(error = ?error, "sponsored paid send was refused before upstream");
            Rejection::sponsorship_denied(error)
        })?
        .ok_or(Rejection::SPONSORSHIP_UNAVAILABLE)?;
        body = Bytes::from(rewritten);
        held = Some(reserved);
    }

    // Claimed last, so nothing between here and the answer returns early
    // with them.
    let (body, carried_notices) = match (&brain_agent, &state.screens) {
        (Some(agent), Some(screens)) if endpoint == Endpoint::Messages => {
            screen_notices::deliver(body, &parts.headers, screens, agent).await
        }
        _ => (body, Vec::new()),
    };
    if let Some(held) = held.as_mut() {
        held.sending();
    }
    let upstream = state
        .client
        .post(format!("{}{}", state.upstream_url, endpoint.path()))
        .headers(upstream_headers(&parts.headers, api_key))
        .body(body)
        .send()
        .await
        .inspect_err(|error| tracing::warn!(error = ?error, "anthropic request failed"));
    // Release only when the request provably never went out, or was turned
    // away by a rate or spend limit before the model ran. Any other failure
    // leaves the hold until its expiry, so an unknown outcome still counts.
    let unspent = match &upstream {
        Ok(refused) => refused.status() == StatusCode::TOO_MANY_REQUESTS,
        Err(error) => error.is_connect() || error.is_builder(),
    };
    let released = if unspent && let Some(held) = held.take() {
        held.unspent().await;
        true
    } else {
        false
    };

    // The notices count as delivered only once a finished answer was handed
    // whole to the caller's connection (not necessarily read by the agent):
    // a refused or failed request, a stream that broke or ended in an
    // `error` event after its 200, a body that broke, or a caller that hung
    // up first gives them to the next request.
    let notices = state
        .screens
        .as_ref()
        .filter(|_| !carried_notices.is_empty())
        .map(|screens| CarriedNotices {
            screens: Arc::clone(screens),
            claims: carried_notices,
        });
    let accepted = upstream
        .as_ref()
        .is_ok_and(|upstream| upstream.status().is_success());
    let notices = if accepted {
        notices
    } else {
        settle(notices, false).await;
        None
    };
    let upstream = upstream.map_err(|_| Rejection::UPSTREAM_UNREACHABLE)?;

    let status = upstream.status();
    span.record("http.response.status_code", i64::from(status.as_u16()));
    if status.is_success() {
        span.record("anthropic_gateway.outcome", "forwarded");
    } else {
        span.record("anthropic_gateway.outcome", "upstream_error");
        if status.is_server_error() {
            span.record("otel.status_code", "ERROR");
        }
    }

    let headers = returned_headers(upstream.headers());
    let streaming = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("text/event-stream"));

    let sponsorship_hold_id = held.map(HeldSend::answered);
    let meter = (endpoint == Endpoint::Messages).then(|| UsageMeter {
        recorder: state.recorder.clone(),
        context: {
            let context = match &brain_agent {
                Some(agent) => UsageContext::new(AiFeature::AgentSession, owner)
                    .with_entity(entity)
                    .with_agent_user(agent.clone()),
                None => UsageContext::new(AiFeature::AgentSession, owner).with_entity(entity),
            };
            match sponsorship_hold_id {
                Some(hold_id) => context.with_sponsorship_hold_id(hold_id),
                None => context,
            }
        },
        without_usage: match (sponsorship_hold_id, released) {
            (Some(_), _) => Some(Settlement::HoldKept),
            (None, true) => None,
            (None, false) => Some(Settlement::NoUsage),
        },
        model: model.pricing_id(),
        usage: TokenUsage::default(),
        span: span.clone(),
        wake,
    });
    if endpoint == Endpoint::Messages {
        span.record("anthropic_gateway.stream", streaming);
    }

    let body = if streaming {
        let (caller, chunks) = tokio::sync::mpsc::channel(STREAM_BUFFER_CHUNKS);
        let chunks = tokio_stream::wrappers::ReceiverStream::new(chunks);
        let (mut meter, mut parser) = (meter, SseUsage::default());
        let (watch, body) = match notices.map(NoticeWatch::new) {
            Some((watch, tail)) => (Some(watch), Body::from_stream(chunks.chain(tail))),
            None => (None, Body::from_stream(chunks)),
        };
        tokio::spawn(
            async move {
                let mut slot = slot;
                pump_with(
                    Box::pin(upstream.bytes_stream()),
                    move |chunk| observe(&mut meter, &mut parser, chunk),
                    watch,
                    caller,
                    // A hung-up caller's stream still drains, counted apart
                    // so an interrupt doesn't hold a live slot.
                    || slot.drain(),
                )
                .await;
                drop(slot);
            }
            .instrument(span.clone()),
        );
        body
    } else {
        let bytes = match read_limited(upstream).await {
            Ok(bytes) => bytes,
            Err(rejection) => {
                settle(notices, false).await;
                return Err(rejection);
            }
        };
        if let Some(mut meter) = meter
            && let Some(usage) = usage::from_json_body(&bytes)
        {
            meter.usage = usage;
        }
        drop(slot);
        match notices.map(NoticeWatch::new) {
            Some((watch, tail)) => {
                tokio::spawn(watch.settle(true).instrument(span.clone()));
                let whole = futures::stream::once(std::future::ready(Ok(bytes)));
                Body::from_stream(whole.chain(tail))
            }
            None => Body::from(bytes),
        }
    };

    let mut response = Response::new(body);
    *response.status_mut() = status;
    *response.headers_mut() = headers;
    Ok(response)
}

async fn authenticate_brain(
    brains: &dyn brain::BrainAuthenticator,
    bindings: Option<&brain::SponsorshipBindings>,
    headers: &HeaderMap,
) -> Result<(brain::BrainCaller, Option<brain::BrainExecutionIdentity>), Rejection> {
    // Read before any identity is resolved. A credential: never recorded on
    // the span, logged, or forwarded (`FORWARDED_REQUEST_HEADERS`). A value
    // that is not text still counts as a binding, so it is refused.
    let binding = headers
        .get(agent_wake::SPONSORSHIP_BINDING_HEADER)
        .map(|value| value.to_str().unwrap_or_default());
    let bearer = headers
        .typed_get::<Authorization<Bearer>>()
        .ok_or(Rejection::BRAIN_UNAUTHENTICATED)?;
    let caller = brains
        .authenticate(bearer.token())
        .await
        .map_err(|error| match error {
            brain::BrainLookupError::Held { retry_after } => Rejection::agent_held(retry_after),
            brain::BrainLookupError::Failed(report) => {
                tracing::error!(error = ?report, "could not authenticate a brain");
                Rejection::UPSTREAM_UNREACHABLE
            }
        })?
        .ok_or(Rejection::BRAIN_UNAUTHENTICATED)?;
    // A bare key proves the agent, never who sent the turn: only a
    // scheduler-provided binding yields an initiator or sponsorship terms.
    // A verified sponsorship binding bills the schedule's payer under its
    // live grant; while the agent's sponsored run is open, a call without
    // one is refused rather than billed to its creator.
    let bound = match bindings {
        Some(bindings) => bindings
            .bind(&caller, binding)
            .await
            .map_err(Rejection::binding_refused)?,
        None if binding.is_some() => return Err(Rejection::SPONSORSHIP_UNAVAILABLE),
        None => None,
    };
    let identity = match bound {
        Some(identity) => Some(identity),
        None => brains.execution_identity(&caller).await,
    };
    Ok((caller, identity))
}

pub(crate) type UpstreamChunks =
    Pin<Box<dyn futures::Stream<Item = reqwest::Result<axum::body::Bytes>> + Send>>;

/// Picodollars to micro-USD, rounding up so a hold never understates its bound.
fn picodollars_to_micro_usd_ceil(picodollars: u64) -> Option<i64> {
    let micro_usd = picodollars.checked_add(999_999)? / 1_000_000;
    i64::try_from(micro_usd).ok()
}

/// Screen notices a request carried, settled once its answer finished.
struct CarriedNotices {
    screens: Arc<crate::computers::screen::Screens>,
    claims: Vec<computer_screen_core::models::NoticeClaim>,
}

/// Delete the notices when the model's answer `finished`, or give them to
/// the next request.
async fn settle(notices: Option<CarriedNotices>, finished: bool) {
    let Some(CarriedNotices { screens, claims }) = notices else {
        return;
    };
    let settled = if finished {
        screens.notices_delivered(&claims).await
    } else {
        screens.notices_returned(&claims).await
    };
    if let Err(error) = settled {
        tracing::warn!(error = ?error, finished, "could not settle screen notices");
    }
}

/// The end of an answer that carried notices: the body's last part, which
/// resolves only once the caller's connection took everything before it.
type NoticeTail = Pin<
    Box<dyn futures::Stream<Item = Result<axum::body::Bytes, std::io::Error>> + Send + 'static>,
>;

/// Carried notices waiting for the caller's connection to take the whole
/// answer.
pub(crate) struct NoticeWatch {
    notices: CarriedNotices,
    /// Sent by the body's tail once the connection took everything before it,
    /// with a way to hold the body's end until the notices are settled;
    /// dropped unsent when the caller hung up first.
    read: tokio::sync::oneshot::Receiver<tokio::sync::oneshot::Sender<()>>,
}

impl NoticeWatch {
    /// The watch, and the tail to put last in the answer's body.
    fn new(notices: CarriedNotices) -> (Self, NoticeTail) {
        let (read_to_end, read) = tokio::sync::oneshot::channel();
        let tail = futures::stream::once(async move {
            let (settled, settling) = tokio::sync::oneshot::channel();
            if read_to_end.send(settled).is_ok() {
                // The body ends once the notices are settled.
                let _ = settling.await;
            }
        })
        .filter_map(|()| std::future::ready(None::<Result<axum::body::Bytes, std::io::Error>>));
        (Self { notices, read }, Box::pin(tail))
    }

    /// Settle once the connection took the whole answer: delivered when the
    /// answer `finished`, given back when it didn't or the caller hung up.
    async fn settle(self, finished: bool) {
        let Self { notices, read } = self;
        match read.await {
            Ok(settled) => {
                settle(Some(notices), finished).await;
                let _ = settled.send(());
            }
            Err(_) => settle(Some(notices), false).await,
        }
    }
}

/// Streams `upstream` to the caller, showing each chunk to `observe` (which
/// meters it, and says whether the answer has stopped so far). When the
/// caller hangs up, its notices go back at once (it never had the answer),
/// and the rest is still read (for at most [`DRAIN_TIMEOUT`]) so the final
/// usage is recorded: an abort must not skip output billing. Otherwise the
/// notices settle once the connection took the whole stream: delivered only
/// when the answer stopped and no chunk broke.
pub(crate) async fn pump<Observe>(
    upstream: UpstreamChunks,
    observe: Observe,
    notices: Option<NoticeWatch>,
    caller: tokio::sync::mpsc::Sender<Result<axum::body::Bytes, std::io::Error>>,
) where
    Observe: FnMut(&reqwest::Result<axum::body::Bytes>) -> bool + Send,
{
    pump_with(upstream, observe, notices, caller, || {}).await;
}

/// [`pump`], calling `hung_up` once when the caller hangs up, before the
/// rest is drained.
async fn pump_with<Observe, HungUp>(
    mut upstream: UpstreamChunks,
    mut observe: Observe,
    notices: Option<NoticeWatch>,
    caller: tokio::sync::mpsc::Sender<Result<axum::body::Bytes, std::io::Error>>,
    hung_up: HungUp,
) where
    Observe: FnMut(&reqwest::Result<axum::body::Bytes>) -> bool + Send,
    HungUp: FnOnce() + Send,
{
    let mut broke = false;
    let mut stopped = false;
    while let Some(chunk) = upstream.next().await {
        broke |= chunk.is_err();
        stopped = observe(&chunk);
        if caller
            .send(chunk.map_err(std::io::Error::other))
            .await
            .is_err()
        {
            hung_up();
            if let Some(NoticeWatch { notices, .. }) = notices {
                settle(Some(notices), false).await;
            }
            let drain = async {
                while let Some(chunk) = upstream.next().await {
                    observe(&chunk);
                }
            };
            if tokio::time::timeout(DRAIN_TIMEOUT, drain).await.is_err() {
                tracing::warn!("a model stream outlived its drain after the caller hung up");
            }
            return;
        }
    }
    // The caller's stream ends here; its tail waits for the notices.
    drop(caller);
    if let Some(notices) = notices {
        notices.settle(stopped && !broke).await;
    }
}

/// Meters `chunk`; whether the answer has stopped so far.
fn observe(
    meter: &mut Option<UsageMeter>,
    parser: &mut SseUsage,
    chunk: &reqwest::Result<axum::body::Bytes>,
) -> bool {
    match chunk {
        Ok(bytes) => {
            parser.observe(bytes);
            if let Some(meter) = meter.as_mut() {
                meter.usage = parser.usage();
            }
        }
        Err(error) => {
            let span = meter
                .as_ref()
                .map_or_else(Span::current, |meter| meter.span.clone());
            tracing::warn!(parent: &span, error = ?error, "anthropic stream broke");
            span.record("anthropic_gateway.outcome", "stream_error");
            span.record("otel.status_code", "ERROR");
        }
    }
    parser.stopped()
}

/// The session whose egress token the request carries: as a bearer, or as
/// `x-api-key` (what an Anthropic SDK sends its API key as).
async fn authenticate<Sessions: AgentSessionRepo>(
    sessions: &Sessions,
    headers: &HeaderMap,
) -> Result<AgentSession, Rejection> {
    let bearer = headers.typed_get::<Authorization<Bearer>>();
    let token = match &bearer {
        Some(bearer) => bearer.token(),
        None => headers
            .get("x-api-key")
            .and_then(|key| key.to_str().ok())
            .ok_or(Rejection::UNAUTHENTICATED)?,
    };
    authenticate_session(sessions, &SessionToken::new(token).hash())
        .await
        .map_err(|_| Rejection::UNAUTHENTICATED)
}

/// Whether the session runs in a sandbox this deployment provisions.
fn in_a_macro_sandbox(session: &AgentSession) -> bool {
    agent_harness_core::model::AgentKind::for_session(session.bot_id, &session.harness)
        .is_ok_and(|kind| kind == agent_harness_core::model::AgentKind::SandboxedCoder)
}

fn upstream_headers(caller: &HeaderMap, api_key: &HeaderValue) -> HeaderMap {
    let mut headers = HeaderMap::new();
    for name in FORWARDED_REQUEST_HEADERS {
        for value in caller.get_all(*name) {
            headers.append(HeaderName::from_static(name), value.clone());
        }
    }
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    headers.insert(HeaderName::from_static("x-api-key"), api_key.clone());
    headers
}

fn returned_headers(upstream: &HeaderMap) -> HeaderMap {
    let mut headers = HeaderMap::new();
    for name in RETURNED_RESPONSE_HEADERS {
        if let Some(value) = upstream.get(*name) {
            headers.insert(HeaderName::from_static(name), value.clone());
        }
    }
    headers
}

async fn read_limited(upstream: reqwest::Response) -> Result<axum::body::Bytes, Rejection> {
    let mut body = Vec::new();
    let mut chunks = upstream.bytes_stream();
    while let Some(chunk) = chunks.next().await {
        let chunk = chunk
            .inspect_err(|error| tracing::warn!(error = ?error, "anthropic response broke"))
            .map_err(|_| Rejection::UPSTREAM_UNREACHABLE)?;
        if body.len() + chunk.len() > MAX_RESPONSE_BYTES {
            return Err(Rejection::UPSTREAM_UNREACHABLE);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body.into())
}

/// Records a response's usage once it is finished: when a stream ends or its
/// caller goes away, or when a buffered body has been read.
struct UsageMeter {
    recorder: Arc<dyn UsageRecorder>,
    context: UsageContext,
    /// How the call is left when it reports no usage; `None` when its hold
    /// was already released, which recorded that.
    without_usage: Option<Settlement>,
    model: &'static str,
    usage: TokenUsage,
    /// Kept open until the response is finished.
    span: Span,
    /// The brain call's wake, stamped again when the answer ends.
    wake: Option<EndStamp>,
}

/// The stamp a brain message's wake gets when its answer ends.
struct EndStamp {
    wakes: Arc<dyn crate::teammates::WakeStamper>,
    stamp: teammate_billing_core::models::WakeStamp,
    tasks: tokio_util::task::TaskTracker,
}

impl Drop for UsageMeter {
    fn drop(&mut self) {
        let usage = self.usage;
        self.span.record(
            "gen_ai.usage.input_tokens",
            i64::try_from(usage.input).unwrap_or(i64::MAX),
        );
        self.span.record(
            "gen_ai.usage.output_tokens",
            i64::try_from(usage.output).unwrap_or(i64::MAX),
        );
        self.span.record(
            "anthropic_gateway.cache_read_tokens",
            i64::try_from(usage.cache_read).unwrap_or(i64::MAX),
        );
        self.span.record(
            "anthropic_gateway.cache_write_tokens",
            i64::try_from(usage.cache_write).unwrap_or(i64::MAX),
        );
        if let Some(EndStamp {
            wakes,
            stamp,
            tasks,
        }) = self.wake.take()
        {
            tasks.spawn(async move { wakes.stamp(stamp).await }.instrument(self.span.clone()));
        }
        if usage.is_empty() {
            if let Some(settlement) = self.without_usage {
                settlement.record_on(&self.span);
            }
            return;
        }
        Settlement::UsageRecorded.record_on(&self.span);
        self.recorder.record(
            self.context
                .clone()
                .into_event(self.model.to_owned(), usage.amount()),
        );
    }
}

/// A refusal in the Anthropic error shape, so Anthropic clients surface it.
#[derive(Debug)]
struct Rejection {
    status: StatusCode,
    /// Anthropic's `error.type`.
    kind: &'static str,
    /// Low-cardinality span outcome.
    outcome: &'static str,
    message: std::borrow::Cow<'static, str>,
    /// Sent as `Retry-After`, so the client backs off and retries.
    retry_after_seconds: Option<u64>,
    /// Sent as `x-macro-refusal`, for a refusal a runtime acts on.
    refusal: Option<RefusalCode>,
}

impl Rejection {
    const BRAIN_UNAUTHENTICATED: Self = Self {
        status: StatusCode::UNAUTHORIZED,
        kind: "authentication_error",
        outcome: "unauthenticated",
        retry_after_seconds: None,
        refusal: None,
        message: std::borrow::Cow::Borrowed(
            "send the agent teammate's Macro API key as `Authorization: Bearer`",
        ),
    };

    const UNAUTHENTICATED: Self = Self {
        status: StatusCode::UNAUTHORIZED,
        kind: "authentication_error",
        outcome: "unauthenticated",
        retry_after_seconds: None,
        refusal: None,
        message: std::borrow::Cow::Borrowed(
            "send the agent session's Macro token as `Authorization: Bearer`",
        ),
    };

    /// Fails closed: agent teammates are off for the calling agent, or its
    /// flags could not be read.
    const AGENT_TEAMMATES_OFF: Self = Self {
        status: StatusCode::FORBIDDEN,
        kind: "permission_error",
        outcome: "agent_teammates_off",
        retry_after_seconds: None,
        refusal: None,
        message: std::borrow::Cow::Borrowed("agent teammates are not enabled for this agent"),
    };

    /// Fails closed: the session is not on a Macro computer, or its lookup
    /// failed.
    const NOT_ON_A_COMPUTER: Self = Self {
        status: StatusCode::FORBIDDEN,
        kind: "permission_error",
        outcome: "not_on_a_computer",
        retry_after_seconds: None,
        refusal: None,
        message: std::borrow::Cow::Borrowed(
            "Macro's Anthropic gateway serves only sessions on a Macro computer",
        ),
    };

    /// The sandboxed coder's session is owned by someone outside Macro staff.
    const SANDBOX_OUTSIDE_STAFF: Self = Self {
        status: StatusCode::FORBIDDEN,
        kind: "permission_error",
        outcome: "sandbox_outside_staff",
        retry_after_seconds: None,
        refusal: None,
        message: std::borrow::Cow::Borrowed(
            "Macro's sandboxed coder serves only sessions owned by Macro staff",
        ),
    };

    /// The owner already has [`limits::MAX_CALLS_IN_FLIGHT`] calls running.
    const TOO_MANY_IN_FLIGHT: Self = Self {
        status: StatusCode::TOO_MANY_REQUESTS,
        kind: "rate_limit_error",
        outcome: "too_many_in_flight",
        retry_after_seconds: Some(limits::IN_FLIGHT_RETRY_AFTER.as_secs()),
        refusal: None,
        message: std::borrow::Cow::Borrowed(
            "too many of this account's model calls are running; retry when one finishes",
        ),
    };

    const NOT_CONFIGURED: Self = Self {
        status: StatusCode::SERVICE_UNAVAILABLE,
        kind: "api_error",
        outcome: "not_configured",
        retry_after_seconds: None,
        refusal: None,
        message: std::borrow::Cow::Borrowed("Macro's Anthropic gateway has no API key configured"),
    };

    /// Fails closed: a sponsored paid call could not be priced or reserved.
    const SPONSORSHIP_UNAVAILABLE: Self = Self {
        status: StatusCode::SERVICE_UNAVAILABLE,
        kind: "api_error",
        outcome: "sponsorship_unavailable",
        retry_after_seconds: None,
        refusal: None,
        message: std::borrow::Cow::Borrowed(
            "this sponsored paid call cannot be priced and reserved",
        ),
    };

    /// Fails closed: the request has no verified token bound to hold against.
    const SPONSORSHIP_UNPRICEABLE: Self = Self::SPONSORSHIP_UNAVAILABLE;

    fn sponsorship_unsupported(detail: String) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            kind: "invalid_request_error",
            outcome: "sponsorship_unsupported",
            retry_after_seconds: None,
            refusal: None,
            message: format!("sponsored call has no verified token bound: {detail}").into(),
        }
    }

    /// A brain call refused for a sponsored scheduled run before anything
    /// reached the provider.
    fn binding_refused(refusal: brain::BindingRefusal) -> Self {
        match refusal {
            brain::BindingRefusal::Refused(message) => Self {
                status: StatusCode::FORBIDDEN,
                kind: "permission_error",
                outcome: "sponsorship_binding_refused",
                retry_after_seconds: None,
                refusal: None,
                message: message.into(),
            },
            brain::BindingRefusal::Denied(reason) => Self {
                status: StatusCode::FORBIDDEN,
                kind: "permission_error",
                outcome: "sponsorship_denied",
                retry_after_seconds: None,
                refusal: None,
                message: reason.message().into(),
            },
            brain::BindingRefusal::Unavailable => Self::SPONSORSHIP_UNAVAILABLE,
        }
    }

    fn sponsorship_denied(error: anyhow::Error) -> Self {
        match error.downcast_ref::<SponsorshipDenied>() {
            Some(denied) if denied.reason == SponsorshipPauseReason::CeilingReached => Self {
                status: StatusCode::FORBIDDEN,
                kind: "permission_error",
                outcome: "sponsorship_ceiling_reached",
                retry_after_seconds: None,
                refusal: None,
                message: error.to_string().into(),
            },
            Some(_) => Self {
                status: StatusCode::FORBIDDEN,
                kind: "permission_error",
                outcome: "sponsorship_denied",
                retry_after_seconds: None,
                refusal: None,
                message: error.to_string().into(),
            },
            None => Self {
                status: StatusCode::SERVICE_UNAVAILABLE,
                kind: "api_error",
                outcome: "sponsorship_unavailable",
                retry_after_seconds: None,
                refusal: None,
                message: error.to_string().into(),
            },
        }
    }

    const UPSTREAM_UNREACHABLE: Self = Self {
        status: StatusCode::SERVICE_UNAVAILABLE,
        kind: "api_error",
        outcome: "upstream_unreachable",
        retry_after_seconds: None,
        refusal: None,
        message: std::borrow::Cow::Borrowed("Anthropic could not be reached"),
    };

    /// A person still drives the agent's computer: back off and retry.
    fn agent_held(retry_after: Duration) -> Self {
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            kind: "overloaded_error",
            outcome: "agent_held",
            message: std::borrow::Cow::Borrowed(
                "a person is driving this agent's computer; retry after they hand it back",
            ),
            retry_after_seconds: Some(retry_after.as_secs()),
            refusal: None,
        }
    }

    /// The owner sent its `count_tokens` calls too fast: retry after `wait`.
    fn count_tokens_paced(wait: Duration) -> Self {
        Self {
            status: StatusCode::TOO_MANY_REQUESTS,
            kind: "rate_limit_error",
            outcome: "count_tokens_paced",
            retry_after_seconds: Some(wait.as_secs() + u64::from(wait.subsec_nanos() > 0)),
            refusal: None,
            message: std::borrow::Cow::Borrowed(
                "too many token counts from this account; retry after the time in `Retry-After`",
            ),
        }
    }

    fn invalid_request(message: &'static str) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            kind: "invalid_request_error",
            outcome: "invalid_request",
            retry_after_seconds: None,
            refusal: None,
            message: message.into(),
        }
    }

    fn model_not_allowed(model: &str) -> Self {
        let allowed: Vec<&str> = ALLOWED_MODELS
            .iter()
            .map(|model| model.request_id())
            .collect();
        // A release Anthropic retired: name its channel's current release
        // here, so the caller can switch instead of guessing.
        if let Some(replacement) = agent_loop::provider_retired(model)
            .and_then(|channel| agent_loop::latest_in_channel(channel, &allowed))
        {
            return Self::model_retired(model, replacement);
        }
        Self {
            status: StatusCode::BAD_REQUEST,
            kind: "invalid_request_error",
            outcome: "model_not_allowed",
            retry_after_seconds: None,
            refusal: None,
            message: format!(
                "model `{model}` is not available on Macro credits; use one of: {}",
                allowed.join(", ")
            )
            .into(),
        }
    }

    /// A release Anthropic retired, with the allowed model that replaces it.
    fn model_retired(model: &str, replacement: &str) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            kind: "invalid_request_error",
            outcome: "model_retired",
            retry_after_seconds: None,
            refusal: None,
            message: format!("model `{model}` is retired; use `{replacement}`").into(),
        }
    }

    fn permission(message: &'static str) -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
            kind: "permission_error",
            outcome: "forbidden",
            retry_after_seconds: None,
            refusal: None,
            message: message.into(),
        }
    }

    /// A teammate whose payer is out of AI credits: the code leads the
    /// message, where Claude Code and Pi surface it, and names the
    /// `x-macro-refusal` header.
    fn out_of_credits(reason: ai_billing_core::DenyReason) -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
            kind: "permission_error",
            outcome: RefusalCode::OutOfAiCredits.as_str(),
            retry_after_seconds: None,
            refusal: Some(RefusalCode::OutOfAiCredits),
            message: brain::BrainRefusal::out_of_credits_message(reason).into(),
        }
    }

    fn from_admission(error: AiAdmissionError) -> Self {
        match error {
            AiAdmissionError::Denied(_)
            | AiAdmissionError::RoutineConsent
            | AiAdmissionError::ProcessingPinned => Self {
                status: StatusCode::FORBIDDEN,
                kind: "permission_error",
                outcome: "admission_denied",
                retry_after_seconds: None,
                refusal: None,
                message: error.to_string().into(),
            },
            AiAdmissionError::Unavailable => Self {
                status: StatusCode::SERVICE_UNAVAILABLE,
                kind: "api_error",
                outcome: "admission_unavailable",
                retry_after_seconds: None,
                refusal: None,
                message: error.to_string().into(),
            },
        }
    }
}

impl IntoResponse for Rejection {
    fn into_response(self) -> Response {
        let mut response = (
            self.status,
            Json(serde_json::json!({
                "type": "error",
                "error": { "type": self.kind, "message": self.message },
            })),
        )
            .into_response();
        if let Some(seconds) = self.retry_after_seconds {
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from(seconds));
        }
        if let Some(code) = self.refusal {
            response.headers_mut().insert(
                HeaderName::from_static(REFUSAL_HEADER),
                HeaderValue::from_static(code.as_str()),
            );
        }
        response
    }
}

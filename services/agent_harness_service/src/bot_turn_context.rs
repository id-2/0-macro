//! Reads what a personal bot is told before each turn from the services that
//! hold it.

use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use agent_inmem_core::bot_context::{
    BotBudget, BotContext, BotContexts, BotServices, OwnerProfile, RunKind,
};
use agent_session_core::model::AgentSessionId;
use agent_session_core::ports::AgentSessionRepo;
use agent_tools::ToolServiceContext;
use ai_admission::bot_limit::BotLimits;
use ai_toolset::action_policy::RunMode;
use async_trait::async_trait;
use bot_id::BotId;
use bots_core::action_modes::{ActionModes, models::Caller, ports::BotRun};
use bots_core::lifecycle::BotPauses;
use bots_core::models::AgentMcpServers;
use bots_outbound::action_modes::PgActionModes;
use connectors_core::models::{ConnectorId, ConnectorKey, Status};
use connectors_core::service::McpConnectionsService;
use email_core::models::UserProvider;
use email_core::ports::EmailUserService as _;
use memory_core::BotMemoryService as _;
use rootcause::Report;
use rox_user_id::user_id::RoxUserIdStr;
use scheduled_action_outbound::pg_initiatives::PgInitiatives;
use skills_core::ports::{BotSkillSetService as _, SkillService as _};
use sqlx::PgPool;
use trigger_context::origin::{RoutineCause, TriggerOrigin};

use crate::routine_code::OwnerTimeZones;

#[cfg(test)]
mod test;

/// How long one part may take. A turn runs without a part that is late.
const PART_DEADLINE: Duration = Duration::from_secs(3);

/// Heads what a bot last proposed on its own, which its owner may answer with
/// a number alone.
const PROPOSED: &str = "What you last proposed to your owner in your chat, by number. None of it \
is done or approved until your owner asks for it there:";

/// What a bot's background work may still spend.
#[async_trait]
pub trait BotBudgets: Send + Sync + 'static {
    /// The budget of `owner`'s `bot`, or `None` when it has none.
    async fn budget(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot: BotId,
    ) -> Result<Option<BotBudget>, Report>;
}

/// Owners' daily limits for their bots, read against recorded usage at the
/// prices billing uses.
pub fn bot_limits(pool: &PgPool) -> BotLimits {
    let prices = ai_billing_core::FALLBACK_TOKEN_PRICES;
    let spend = ai_usage_outbound::PgBotSpend::new(
        pool.clone(),
        ai_usage_core::FallbackTokenRates {
            input: prices.input,
            output: prices.output,
            cache_read: prices.cache_read,
            cache_write: prices.cache_write,
        },
    );
    BotLimits::new(Arc::new(ai_admission::pg_bot_limits::PgBotLimits::new(
        pool.clone(),
        spend,
    )))
}

#[async_trait]
impl BotBudgets for BotLimits {
    async fn budget(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot: BotId,
    ) -> Result<Option<BotBudget>, Report> {
        let day = self
            .day(owner, chrono::Utc::now())
            .await
            .map_err(|error| rootcause::report!(error).into_dynamic())?;
        Ok(day.bot(bot.as_uuid()).map(|today| {
            let left_of_cap = today
                .caps
                .daily_micros
                .map_or(i64::MAX, |cap| (cap - today.spent_micros).max(0));
            BotBudget {
                left_today_micros: day.remaining_micros().min(left_of_cap),
                run_cap_micros: today.caps.run_cap(),
            }
        }))
    }
}

/// What a bot can work with: its skills, its owner's services and its notes.
#[async_trait]
pub trait BotResources: Send + Sync + 'static {
    /// The names of the skills `bot` may use.
    async fn skills(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot: BotId,
    ) -> Result<Vec<String>, Report>;

    /// Which services of `owner` a session given `apps` reaches.
    async fn services(
        &self,
        owner: &RoxUserIdStr<'static>,
        apps: &AgentMcpServers,
    ) -> Result<BotServices, Report>;

    /// What `bot` noted, oldest first.
    async fn memory(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot: BotId,
    ) -> Result<Vec<String>, Report>;
}

/// [`BotResources`] over the services the bot's own tools use.
pub struct ToolResources<Connections> {
    /// The tools' services.
    pub tools: ToolServiceContext,
    /// The owner's connected apps.
    pub connections: Arc<Connections>,
}

#[async_trait]
impl<Connections: McpConnectionsService> BotResources for ToolResources<Connections> {
    async fn skills(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot: BotId,
    ) -> Result<Vec<String>, Report> {
        let skills = self
            .tools
            .skill_tool_context
            .service
            .for_bot(bot)
            .list_skills(owner)
            .await
            .map_err(|error| rootcause::report!(error).into_dynamic())?;
        Ok(skills.into_iter().map(|skill| skill.name).collect())
    }

    async fn services(
        &self,
        owner: &RoxUserIdStr<'static>,
        apps: &AgentMcpServers,
    ) -> Result<BotServices, Report> {
        let inboxes = self
            .tools
            .email_tool_context
            .service
            .get_user_email_links(owner.clone())
            .await
            .map_err(|error| rootcause::report!("{error}").into_dynamic())?;
        let connections = self
            .connections
            .connections(owner)
            .await
            .map_err(|error| rootcause::report!(error).into_dynamic())?;

        let mut services = BotServices {
            connected: inboxes
                .iter()
                .map(|inbox| {
                    let mail = match inbox.provider {
                        UserProvider::Gmail => "Gmail",
                        UserProvider::Outlook => "Outlook",
                        UserProvider::Rox => "Rox mail",
                        UserProvider::Imap => "IMAP mail",
                    };
                    format!("{mail} {}", inbox.email_address.0.as_ref())
                })
                .collect(),
            missing: Vec::new(),
        };
        match apps {
            AgentMcpServers::OwnerConnections => services
                .connected
                .extend(connections.handles().map(|handle| handle.name().to_owned())),
            AgentMcpServers::Selected { servers } => {
                for app in servers {
                    let connected = ConnectorId::parse(&app.app_slug).is_ok_and(|id| {
                        connections.status(&ConnectorKey::App(id)) == Status::Connected
                    });
                    let list = if connected {
                        &mut services.connected
                    } else {
                        &mut services.missing
                    };
                    list.push(app.server_name.clone());
                }
            }
        }
        Ok(services)
    }

    async fn memory(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot: BotId,
    ) -> Result<Vec<String>, Report> {
        let entries = self
            .tools
            .memory_tool_context
            .service
            .bot_entries(owner, bot)
            .await
            .map_err(|error| rootcause::report!(error).into_dynamic())?;
        Ok(entries
            .unwrap_or_default()
            .into_iter()
            .map(|entry| entry.content)
            .collect())
    }
}

/// [`BotContexts`] over the services of this host.
pub struct BotTurnContexts<Sessions> {
    /// The database the owner's profile is in.
    pub pool: PgPool,
    /// The bots' sessions.
    pub sessions: Sessions,
    /// What owners let their bots do.
    pub modes: Arc<ActionModes<PgActionModes>>,
    /// Which bots are paused.
    pub pauses: Arc<dyn BotPauses>,
    /// What background work may spend.
    pub budgets: Arc<dyn BotBudgets>,
    /// What bots work with.
    pub resources: Arc<dyn BotResources>,
    /// The owners' time zones.
    pub time_zones: Arc<dyn OwnerTimeZones>,
}

/// One part of the context, or `None` when it fails or is late: the turn runs
/// without it. What the bot may do is decided again at each action.
async fn part<T>(
    name: &'static str,
    read: impl Future<Output = Result<T, Report>> + Send,
) -> Option<T> {
    match tokio::time::timeout(PART_DEADLINE, read).await {
        Ok(Ok(value)) => Some(value),
        Ok(Err(error)) => {
            tracing::warn!(error = ?error, part = name, "a part of a bot's context could not be read");
            None
        }
        Err(_) => {
            tracing::warn!(part = name, "a part of a bot's context was late");
            None
        }
    }
}

fn run_kind(run: BotRun, origin: &TriggerOrigin) -> RunKind {
    if run.mode == RunMode::Draft {
        return RunKind::DryRun;
    }
    // A finished run's session goes on as a conversation.
    if run.automation.is_none() {
        return RunKind::Conversation;
    }
    match origin {
        TriggerOrigin::Routine {
            firing: RoutineCause::Event { .. },
            ..
        } => RunKind::Event,
        TriggerOrigin::Routine {
            firing: RoutineCause::Manual,
            ..
        } => RunKind::ByHand,
        _ => RunKind::Schedule,
    }
}

impl<Sessions: AgentSessionRepo> BotTurnContexts<Sessions> {
    async fn profile(&self, owner: &RoxUserIdStr<'static>) -> Result<OwnerProfile, Report> {
        let row = sqlx::query!(
            r#"
            SELECT
                NULLIF(concat_ws(' ', NULLIF(info.first_name, ''), NULLIF(info.last_name, '')), '')
                    AS name,
                info.title,
                COALESCE(account.language, team.language) AS language
            FROM "User" AS account
            LEFT JOIN rox_user_info AS info ON info.rox_user_id = account.rox_user_id
            LEFT JOIN team_user AS member ON member.user_id = account.id
            LEFT JOIN team ON team.id = member.team_id
            WHERE account.id = $1
            "#,
            owner.as_ref(),
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(|error| rootcause::report!(error).into_dynamic())?;
        Ok(row.map_or_else(OwnerProfile::default, |row| OwnerProfile {
            name: row.name,
            language: row.language,
            time_zone: None,
            role: row.title,
        }))
    }

    async fn read(
        &self,
        session: AgentSessionId,
        owner: &RoxUserIdStr<'static>,
        bot: BotId,
    ) -> BotContext {
        let caller = Caller {
            user: owner.clone(),
            is_program: false,
        };
        let session_parts = async {
            let row = part("session", async {
                self.sessions
                    .get(session)
                    .await
                    .map_err(|error| rootcause::report!(error).into_dynamic())
            })
            .await?;
            let (run, services) = tokio::join!(
                part("run", async {
                    self.modes
                        .run_of(session.as_uuid())
                        .await
                        .map_err(|error| rootcause::report!(error).into_dynamic())
                }),
                part("services", self.resources.services(owner, &row.mcp_servers)),
            );
            Some((run.map(|run| run_kind(run, &row.origin)), services))
        };
        let (session_parts, paused, modes, budget, skills, memory, proposal, profile, time_zone) = tokio::join!(
            session_parts,
            part("pause", async {
                self.pauses
                    .is_paused(bot)
                    .await
                    .map_err(|error| rootcause::report!(error).into_dynamic())
            }),
            part("modes", async {
                self.modes
                    .modes(&caller, bot)
                    .await
                    .map_err(|error| rootcause::report!(error).into_dynamic())
            }),
            part("budget", self.budgets.budget(owner, bot)),
            part("skills", self.resources.skills(owner, bot)),
            part("memory", self.resources.memory(owner, bot)),
            part("proposal", async {
                PgInitiatives::new(self.pool.clone())
                    .last_proposal(bot)
                    .await
                    .map_err(|error| rootcause::report!("{error:?}").into_dynamic())
            }),
            part("profile", self.profile(owner)),
            part("time zone", async {
                Ok(self.time_zones.time_zone(owner).await)
            }),
        );
        let (run, services) = session_parts.unwrap_or_default();
        // Told as one of the bot's notes, which it reads as data: it was
        // written from what other people sent. Only its owner's modes can be
        // read, so a session of anybody else hears nothing of it.
        let mut memory = memory.unwrap_or_default();
        if let Some(proposal) = proposal.flatten().filter(|_| modes.is_some()) {
            memory.push(format!("{PROPOSED}\n{proposal}"));
        }

        BotContext {
            bot,
            owner: owner.clone(),
            profile: OwnerProfile {
                time_zone: time_zone.flatten(),
                ..profile.unwrap_or_default()
            },
            run,
            paused,
            modes: modes.map(|modes| {
                modes
                    .into_iter()
                    .map(|setting| (setting.action_type, setting.mode))
                    .collect()
            }),
            budget: budget.flatten(),
            skills,
            services,
            memory,
        }
    }
}

impl<Sessions: AgentSessionRepo> BotContexts for BotTurnContexts<Sessions> {
    fn is_personal<'a>(
        &'a self,
        session: AgentSessionId,
    ) -> Pin<Box<dyn Future<Output = bool> + Send + 'a>> {
        Box::pin(async move {
            let personal = part("bot", async {
                self.modes
                    .is_personal(session.as_uuid())
                    .await
                    .map_err(|error| rootcause::report!(error).into_dynamic())
            });
            personal.await == Some(true)
        })
    }

    fn for_turn<'a>(
        &'a self,
        session: AgentSessionId,
        owner: &'a RoxUserIdStr<'static>,
        bot: BotId,
    ) -> Pin<Box<dyn Future<Output = BotContext> + Send + 'a>> {
        Box::pin(self.read(session, owner, bot))
    }
}

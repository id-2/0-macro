//! Installing a bot template and updating the bots made from one.
//!
//! The install is one more kind of run inside the two-phase `apply`: the claim and the consent are the lifecycle's,
//! and only a person's apply gets here. The bot is created by its own service in its own transaction, under an id
//! taken from the operation, so a lost run is undone by deleting that id.

use std::collections::BTreeSet;
use std::sync::Arc;

use extension_manifest::BotTemplate;
use uuid::Uuid;

use super::{ExtensionLifecycle, Progress, Stop, entry};
use crate::domain::bot_template::{
    BotChanges, BotOrigin, BotPart, BotPreview, BotTemplateInstaller, BotUpdateOffer,
    CreateBotError, RenderedBot, TemplateBot, handles,
};
use crate::domain::lifecycle;
use crate::domain::models::{
    Actor, ActorKind, Admission, AuditAction, AuditDecision, AuditEntry, Blocked, Change,
    ChangeKind, ErrorCode, LifecycleError, Operation, OperationId, OperationPhase, PackageId,
    PortError, Profile, ProfileOwner, RESULT_OK, ReleaseFacts, UserId, Version,
};
use crate::domain::ports::{
    AuditSink, Catalog, ChangeReview, Clock, ConsentRedemption, ConsentState, LifecycleStore,
    PermissionBroker, ReleaseHost,
};

#[cfg(test)]
mod test;

/// The bot part of a plan.
pub(super) struct PlannedBot {
    pub(super) preview: BotPreview,
    /// Why the person cannot have it.
    pub(super) blocked: Option<Blocked>,
}

impl<Store, Cat, Broker, Audit, Host, Clk> ExtensionLifecycle<Store, Cat, Broker, Audit, Host, Clk>
where
    Store: LifecycleStore,
    Cat: Catalog,
    Broker: PermissionBroker<Store::Tx>,
    Audit: AuditSink<Store::Tx>,
    Host: ReleaseHost,
    Clk: Clock,
{
    /// Install bot templates through `bots`.
    #[must_use]
    pub fn with_bot_templates(mut self, bots: Arc<dyn BotTemplateInstaller>) -> Self {
        self.bots = Some(bots);
        self
    }

    fn installer(&self) -> Result<&dyn BotTemplateInstaller, ErrorCode> {
        self.bots.as_deref().ok_or(ErrorCode::HostUnavailable)
    }

    /// The release an `install` targets and the template it carries.
    async fn template_of(
        &self,
        change: &Change,
    ) -> Result<Option<(ReleaseFacts, BotTemplate)>, PortError> {
        if change.kind != ChangeKind::Install {
            return Ok(None);
        }
        let (_, Some(release)) = self.release_facts(change, None).await? else {
            return Ok(None);
        };
        let template = self
            .catalog
            .bot_template(&release.package_id, &release.version)
            .await?;
        Ok(template.map(|template| (release, template)))
    }

    /// What a plan that installs a bot template shows, or `None` for any other plan. A template is installed
    /// alone, into the person's own profile: the bot belongs to one person.
    pub(super) async fn preview_bot(
        &self,
        tx: &mut Store::Tx,
        actor: &Actor,
        profile: &Profile,
        changes: &[Change],
    ) -> Result<Option<PlannedBot>, LifecycleError> {
        let mut found = None;
        for change in changes {
            match self.template_of(change).await? {
                Some((_, template)) => found = Some((change, template)),
                None if change.bot.is_some() => return Err(ErrorCode::InvalidInput.into()),
                None => {}
            }
        }
        let Some((change, template)) = found else {
            return Ok(None);
        };
        if changes.len() != 1 || !matches!(profile.owner, ProfileOwner::Personal { .. }) {
            return Err(ErrorCode::InvalidInput.into());
        }

        let installer = self.installer()?;
        let install = change.bot.clone().unwrap_or_default();
        // The preview shows no automation id, so any operation id renders it.
        let bot = RenderedBot::new(&template, &install, OperationId(Uuid::nil()))?;
        let connected = installer.connected(&actor.user_id, &bot.apps()).await?;
        let has_bot = self
            .existing_bot(tx, installer, &actor.user_id, &change.package_id)
            .await?
            .is_some();
        // A person who already has the bot gets that one, which takes no other slot.
        let blocked = if has_bot || installer.has_room(&actor.user_id).await? {
            None
        } else {
            Some(Blocked {
                code: ErrorCode::BotLimitReached,
                package_id: change.package_id.clone(),
            })
        };
        Ok(Some(PlannedBot {
            preview: bot.preview(&connected),
            blocked,
        }))
    }

    /// The person's oldest bot made from `template_id` that they still have.
    async fn existing_bot(
        &self,
        tx: &mut Store::Tx,
        installer: &dyn BotTemplateInstaller,
        owner: &UserId,
        template_id: &PackageId,
    ) -> Result<Option<Uuid>, PortError> {
        for origin in self.store.bot_origins(tx, owner).await? {
            if origin.template_id != *template_id {
                continue;
            }
            // The origin of a deleted bot stays until `template_bots` forgets it.
            if installer.contents(owner, origin.bot_id).await?.is_some() {
                return Ok(Some(origin.bot_id));
            }
        }
        Ok(None)
    }

    /// Create the bot a person confirmed, and record where it came from. A person who still has a bot from the
    /// template gets that one, unchanged.
    pub(super) async fn run_bot_install(
        &self,
        tx: &mut Store::Tx,
        actor: &Actor,
        operation: &Operation,
        profile: &Profile,
        progress: &mut Progress,
    ) -> Result<(), Stop> {
        // Holding the row keeps `recover` from settling this operation while the bot is being created.
        let claimed = self
            .store
            .operation(tx, operation.id)
            .await?
            .is_some_and(|stored| stored.phase == OperationPhase::Confirmed);
        if !claimed {
            return Err(Stop::Refused(ErrorCode::PlanStale));
        }

        let [change] = operation.plan.changes.as_slice() else {
            return Err(Stop::Refused(ErrorCode::InvalidInput));
        };
        let (release, template) = self
            .template_of(change)
            .await?
            .ok_or(ErrorCode::ReleaseUnknown)?;
        lifecycle::plan_step(change, None, None, Some(&release))?;
        let verdict = self
            .broker
            .review_change(
                tx,
                ChangeReview {
                    actor,
                    profile,
                    change,
                    install: None,
                    from: None,
                    to: Some(&release),
                },
            )
            .await?;
        if let Some(code) = verdict.denied {
            return Err(Stop::Refused(code));
        }

        // A template asks for no capability, so its consent has no install to grant anything to.
        let consent = self
            .broker
            .redeem_consent(
                tx,
                ConsentRedemption {
                    actor,
                    operation_id: operation.id,
                    digest: &operation.plan.digest,
                    profile_id: profile.id,
                    targets: &[],
                },
            )
            .await?;
        match consent {
            ConsentState::Redeemed => {}
            ConsentState::Missing { review_id } => return Err(Stop::Consent { review_id }),
            ConsentState::Rejected { code } => return Err(Stop::Refused(code)),
        }

        let installer = self.installer()?;
        // Two plans confirmed at once must not both find that there is no bot yet.
        self.store.lock_bot_installs(tx, &actor.user_id).await?;
        progress.existing_bot = self
            .existing_bot(tx, installer, &actor.user_id, &release.package_id)
            .await?;
        if let Some(bot_id) = progress.existing_bot {
            tracing::info!(%bot_id, "the person already has the bot of this template");
            return Ok(());
        }

        let install = change.bot.clone().unwrap_or_default();
        let bot = RenderedBot::new(&template, &install, operation.id)?;
        let connected = installer.connected(&actor.user_id, &bot.apps()).await?;
        let bot_id = self
            .create_bot(installer, actor, &bot, operation.id, &connected, &template)
            .await?;
        progress.bot = Some(bot_id);

        let origin = bot.origin(
            bot_id,
            &actor.user_id,
            operation.id,
            (&release.package_id, &release.version),
            &install,
        );
        self.store.insert_bot_origin(tx, &origin).await?;
        progress.audit.push(AuditEntry {
            package_id: Some(release.package_id.clone()),
            version: Some(release.version.clone()),
            ..entry(
                actor,
                Some(operation.id),
                profile,
                None,
                AuditAction::Install,
                Some(AuditDecision::Allow),
                RESULT_OK,
            )
        });
        Ok(())
    }

    /// Create the bot under the first free handle.
    async fn create_bot(
        &self,
        installer: &dyn BotTemplateInstaller,
        actor: &Actor,
        bot: &RenderedBot<'_>,
        operation_id: OperationId,
        connected: &BTreeSet<String>,
        template: &BotTemplate,
    ) -> Result<Uuid, Stop> {
        for handle in handles(template.handle.as_str()) {
            let new_bot = bot.new_bot(operation_id.0, handle, connected);
            match installer.create(&actor.user_id, &new_bot).await {
                Ok(created) => return Ok(created.bot_id),
                Err(CreateBotError::HandleTaken) => {}
                Err(CreateBotError::LimitReached) => {
                    return Err(Stop::Refused(ErrorCode::BotLimitReached));
                }
                Err(CreateBotError::Port(error)) => return Err(Stop::Port(error)),
            }
        }
        Err(Stop::Refused(ErrorCode::HostUnavailable))
    }

    /// Delete a bot whose install did not commit. A commit whose answer was lost may have succeeded, so the
    /// stored operation decides. Whatever is left here, `recover` finishes.
    pub(super) async fn discard_uncommitted_bot(
        &self,
        actor: &Actor,
        operation_id: OperationId,
        bot_id: Uuid,
    ) {
        let stored = async {
            let mut tx = self.store.begin().await?;
            self.own_operation(&mut tx, actor, operation_id).await
        }
        .await;
        if stored.is_ok_and(|operation| operation.phase == OperationPhase::Confirmed) {
            self.discard_bot(&actor.user_id, bot_id).await;
        }
    }

    /// Whether the bot is certainly gone.
    pub(super) async fn discard_bot(&self, owner: &UserId, bot_id: Uuid) -> bool {
        let Ok(installer) = self.installer() else {
            return false;
        };
        installer
            .discard(owner, bot_id)
            .await
            .inspect_err(
                |error| tracing::error!(%error, %bot_id, "an unfinished bot was not deleted"),
            )
            .is_ok()
    }

    // ------------------------------------------------------------------ bots made from templates

    /// The caller's bots made from templates, each with what a newer release offers it. Forgets the origin of a
    /// bot that is gone.
    pub async fn template_bots(&self, actor: &Actor) -> Result<Vec<TemplateBot>, LifecycleError> {
        let mut tx = self.store.begin().await?;
        let origins = self.store.bot_origins(&mut tx, &actor.user_id).await?;
        if origins.is_empty() {
            return Ok(Vec::new());
        }
        let installer = self.installer()?;

        let mut bots = Vec::with_capacity(origins.len());
        for origin in origins {
            let Some(contents) = installer.contents(&actor.user_id, origin.bot_id).await? else {
                self.store.delete_bot_origin(&mut tx, origin.bot_id).await?;
                continue;
            };
            let offered = self.offered_release(&origin.template_id).await?;
            let update = match &offered {
                Some((version, template)) if *version != origin.version => {
                    let parts = RenderedBot::new(template, &origin.install, origin.operation_id)?
                        .offers(&origin, &contents);
                    (!parts.is_empty()).then(|| BotUpdateOffer {
                        version: version.as_str().to_owned(),
                        parts,
                    })
                }
                _ => None,
            };
            bots.push(TemplateBot {
                bot_id: origin.bot_id,
                template_id: origin.template_id.as_str().to_owned(),
                version: origin.version.as_str().to_owned(),
                withdrawn: offered.is_none(),
                update,
            });
        }
        self.store.commit(tx).await?;
        Ok(bots)
    }

    /// The template release the catalog offers now.
    async fn offered_release(
        &self,
        template_id: &PackageId,
    ) -> Result<Option<(Version, BotTemplate)>, PortError> {
        let Some(release) = self.catalog.current(template_id).await? else {
            return Ok(None);
        };
        if release.admission != Admission::Allowed {
            return Ok(None);
        }
        let template = self
            .catalog
            .bot_template(template_id, &release.version)
            .await?;
        Ok(template.map(|template| (release.version, template)))
    }

    /// Give a bot the `parts` its owner chose from the template release `version`, and leave the rest as it is.
    /// Repeating it for a release the bot already follows changes nothing.
    ///
    /// # Errors
    ///
    /// `program_cannot_consent` for a program, `not_found` for a bot that is not the caller's or came from no
    /// template, `plan_stale` when the catalog offers another release or a chosen part is no longer offered,
    /// `host_unavailable` for a port failure.
    pub async fn update_template_bot(
        &self,
        actor: &Actor,
        bot_id: Uuid,
        version: &Version,
        parts: &BTreeSet<BotPart>,
    ) -> Result<(), LifecycleError> {
        if actor.kind != ActorKind::Person {
            return Err(ErrorCode::ProgramCannotConsent.into());
        }
        let mut tx = self.store.begin().await?;
        // The row lock makes a second click wait, then find the release already decided on.
        let origin = self
            .store
            .bot_origin(&mut tx, &actor.user_id, bot_id)
            .await?
            .ok_or(ErrorCode::NotFound)?;
        if origin.version == *version {
            return Ok(());
        }
        let (_, template) = self
            .offered_release(&origin.template_id)
            .await?
            .filter(|(offered, _)| offered == version)
            .ok_or(ErrorCode::PlanStale)?;
        let installer = self.installer()?;
        let contents = installer
            .contents(&actor.user_id, bot_id)
            .await?
            .ok_or(ErrorCode::NotFound)?;

        let bot = RenderedBot::new(&template, &origin.install, origin.operation_id)?;
        let offered: BTreeSet<BotPart> = bot
            .offers(&origin, &contents)
            .into_iter()
            .map(|offer| offer.part)
            .collect();
        if !parts.iter().all(|part| bot.has(part)) {
            return Err(ErrorCode::PlanStale.into());
        }
        // A chosen part that is no longer offered either equals the bot's already, after a lost answer, or was
        // deleted by the owner. Neither is written.
        let chosen: BTreeSet<BotPart> = parts.intersection(&offered).cloned().collect();

        let connected = installer.connected(&actor.user_id, &bot.apps()).await?;
        let changes = bot.changes(&chosen, &connected);
        if changes != BotChanges::default() {
            installer.update(&actor.user_id, bot_id, &changes).await?;
        }
        let decided = bot.decided(&origin, version);
        self.store.update_bot_origin(&mut tx, &decided).await?;
        self.audit
            .record(&mut tx, &updated(actor, &decided))
            .await?;
        self.store.commit(tx).await?;
        Ok(())
    }
}

fn updated(actor: &Actor, origin: &BotOrigin) -> AuditEntry {
    AuditEntry {
        correlation_id: actor.correlation_id,
        operation_id: None,
        actor_id: actor.user_id.clone(),
        actor_kind: actor.kind,
        team_id: None,
        profile_id: None,
        install_id: None,
        package_id: Some(origin.template_id.clone()),
        version: Some(origin.version.clone()),
        action: AuditAction::Update,
        decision: Some(AuditDecision::Allow),
        result_code: RESULT_OK.to_owned(),
    }
}

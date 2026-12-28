//! The support desk service.

#[cfg(test)]
mod test;

use crate::{
    models::{
        SUPPORT_NAME, SupportChannelSummary, SupportError, SupportOwner, SupportParticipant,
        SupportSettings, SupportViewer,
    },
    ports::{PresenceReader, SupportRepo},
};
use chrono::{DateTime, TimeDelta, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use std::{collections::HashMap, sync::Arc};
use uuid::Uuid;

/// Clients ping every minute at the latest, so two missed pings mean offline.
const ONLINE_WINDOW: TimeDelta = TimeDelta::seconds(150);

/// Workspaces, and people without one, that get a channel in one round.
const PROVISION_BATCH: i64 = 100;

/// A support channel an operator may act in, as the support user. Only
/// [`SupportDeskService::open`] makes one.
#[derive(Debug, Clone)]
pub struct OperatorChannel {
    channel_id: Uuid,
    support_user: RoxUserIdStr<'static>,
    operator: RoxUserIdStr<'static>,
}

impl OperatorChannel {
    /// The verified support channel.
    pub fn channel_id(&self) -> Uuid {
        self.channel_id
    }

    /// The account to act as in this channel.
    pub fn support_user(&self) -> &RoxUserIdStr<'static> {
        &self.support_user
    }
}

/// What one provisioning round changed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProvisionOutcome {
    /// Channels created.
    pub created: u64,
    /// People added to their existing channel.
    pub joined: u64,
    /// Channels renamed after their owner.
    pub renamed: u64,
}

/// Support desk operations. Without settings nobody is an operator and no
/// channel is created.
pub struct SupportDeskService<R, P> {
    settings: Option<SupportSettings>,
    repo: Arc<R>,
    presence: Arc<P>,
}

impl<R, P> Clone for SupportDeskService<R, P> {
    fn clone(&self) -> Self {
        Self {
            settings: self.settings.clone(),
            repo: self.repo.clone(),
            presence: self.presence.clone(),
        }
    }
}

impl<R: SupportRepo, P: PresenceReader> SupportDeskService<R, P> {
    /// Create the service.
    pub fn new(settings: Option<SupportSettings>, repo: R, presence: P) -> Self {
        Self {
            settings,
            repo: Arc::new(repo),
            presence: Arc::new(presence),
        }
    }

    fn operator_settings(
        &self,
        user: &RoxUserIdStr<'static>,
    ) -> Result<&SupportSettings, SupportError> {
        self.settings
            .as_ref()
            .filter(|settings| settings.operators.contains(user))
            .ok_or(SupportError::NotFound)
    }

    /// What the desk is for this person.
    #[tracing::instrument(err, skip_all)]
    pub async fn viewer(
        &self,
        user: &RoxUserIdStr<'static>,
    ) -> Result<SupportViewer, SupportError> {
        let Some(settings) = &self.settings else {
            return Ok(SupportViewer::default());
        };
        let is_operator = settings.operators.contains(user);
        // The support account itself is in every support channel; none is "its".
        let channel_id = if *user == settings.support_user {
            None
        } else {
            self.repo.channel_of_member(user).await?
        };
        Ok(SupportViewer {
            is_operator,
            support_user_id: (is_operator || channel_id.is_some())
                .then(|| settings.support_user.to_string()),
            channel_id,
        })
    }

    /// All support channels, for operators only.
    #[tracing::instrument(err, skip_all)]
    pub async fn list(
        &self,
        user: &RoxUserIdStr<'static>,
    ) -> Result<Vec<SupportChannelSummary>, SupportError> {
        let settings = self.operator_settings(user)?;
        Ok(self
            .repo
            .list_channels(&settings.support_user, user)
            .await?)
    }

    /// Verify that this person may answer in this channel.
    #[tracing::instrument(err, skip(self, user))]
    pub async fn open(
        &self,
        user: &RoxUserIdStr<'static>,
        channel_id: Uuid,
    ) -> Result<OperatorChannel, SupportError> {
        let settings = self.operator_settings(user)?;
        if !self.repo.is_support_channel(channel_id).await? {
            return Err(SupportError::NotFound);
        }
        Ok(OperatorChannel {
            channel_id,
            support_user: settings.support_user.clone(),
            operator: user.clone(),
        })
    }

    /// Mark everything in the channel as read by its operator.
    #[tracing::instrument(err, skip_all, fields(channel_id = %channel.channel_id))]
    pub async fn mark_read(&self, channel: &OperatorChannel) -> Result<(), SupportError> {
        Ok(self
            .repo
            .mark_read(channel.channel_id, &channel.operator)
            .await?)
    }

    /// Record who wrote a reply that members see as support's.
    #[tracing::instrument(err, skip_all, fields(channel_id = %channel.channel_id, %message_id))]
    pub async fn record_reply(
        &self,
        channel: &OperatorChannel,
        message_id: Uuid,
    ) -> Result<(), SupportError> {
        Ok(self
            .repo
            .record_reply(message_id, &channel.operator)
            .await?)
    }

    /// People of a support channel and whether they are connected. Only its
    /// members and operators may ask.
    #[tracing::instrument(err, skip(self, user))]
    pub async fn participants(
        &self,
        user: &RoxUserIdStr<'static>,
        channel_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<Vec<SupportParticipant>, SupportError> {
        let settings = self.settings.as_ref().ok_or(SupportError::NotFound)?;
        if !self.repo.is_support_channel(channel_id).await? {
            return Err(SupportError::NotFound);
        }
        let users = self.repo.participants(channel_id).await?;
        if !settings.operators.contains(user) && !users.contains(user) {
            return Err(SupportError::NotFound);
        }

        // Support is there when any of the people behind it is.
        let mut lookup = users.clone();
        lookup.extend(settings.operators.iter().cloned());
        let seen = self
            .presence
            .last_online(&lookup)
            .await
            .inspect_err(|error| tracing::warn!(?error, "presence is unavailable"))
            .unwrap_or_default();
        let support_seen = seen.as_ref().and_then(|seen| {
            settings
                .operators
                .iter()
                .chain([&settings.support_user])
                .filter_map(|user| seen.get(user.as_ref()))
                .max()
                .copied()
        });

        Ok(users
            .into_iter()
            .map(|user| {
                let is_support = user == settings.support_user;
                let last_online_at = if is_support {
                    support_seen
                } else {
                    seen.as_ref()
                        .and_then(|seen| seen.get(user.as_ref()).copied())
                };
                SupportParticipant {
                    user_id: user.to_string(),
                    is_support,
                    online: seen
                        .is_some()
                        .then(|| last_online_at.is_some_and(|at| now - at < ONLINE_WINDOW)),
                    last_online_at,
                }
            })
            .collect())
    }

    /// Who should hear about a message addressed to `recipients` of a channel.
    /// In a support channel the operators take the support user's place.
    /// `sender` is left out: an operator can also be a member who wrote it.
    #[tracing::instrument(skip_all, fields(%channel_id))]
    pub async fn notified(
        &self,
        channel_id: Uuid,
        sender: Option<&RoxUserIdStr<'static>>,
        recipients: std::collections::HashSet<RoxUserIdStr<'static>>,
    ) -> std::collections::HashSet<RoxUserIdStr<'static>> {
        let Some(settings) = &self.settings else {
            return recipients;
        };
        if !recipients.contains(&settings.support_user) {
            return recipients;
        }
        match self.repo.is_support_channel(channel_id).await {
            Ok(true) => {}
            Ok(false) => return recipients,
            Err(error) => {
                tracing::error!(?error, "could not check for a support channel");
                return recipients;
            }
        }
        let mut notified = recipients;
        notified.remove(&settings.support_user);
        notified.extend(
            settings
                .operators
                .iter()
                .filter(|operator| Some(*operator) != sender)
                .cloned(),
        );
        notified
    }

    /// Give workspaces, and people without one, their support channel and keep
    /// members and names current. Creates the support account when needed.
    #[tracing::instrument(err, skip_all, name = "support_desk.provision")]
    pub async fn provision(&self) -> Result<ProvisionOutcome, SupportError> {
        let settings = self
            .settings
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("the support account is not configured"))?;
        if self
            .repo
            .ensure_account(&settings.support_user, SUPPORT_NAME)
            .await?
        {
            tracing::info!("created the support account");
        }

        let mut outcome = ProvisionOutcome::default();
        let staff: Vec<_> = settings
            .operators
            .iter()
            .chain([&settings.support_user])
            .cloned()
            .collect();
        for client in self
            .repo
            .clients_without_channel(&staff, PROVISION_BATCH)
            .await?
        {
            // One broken client must not keep the others without support.
            match self
                .repo
                .create_channel(&client, &settings.support_user)
                .await
            {
                Ok(Some(_)) => outcome.created += 1,
                Ok(None) => {}
                Err(error) => {
                    let team_id = match &client.owner {
                        SupportOwner::Team(id) => Some(id.to_string()),
                        // A person's id is an email address.
                        SupportOwner::Person(_) => None,
                    };
                    tracing::error!(?error, team_id, "could not create a support channel");
                }
            }
        }
        outcome.joined = self
            .repo
            .add_missing_members(&settings.support_user)
            .await?;
        for channel in self.repo.channel_names().await? {
            let name = channel.client.channel_name();
            if name != channel.stored {
                self.repo.rename_channel(channel.channel_id, &name).await?;
                outcome.renamed += 1;
            }
        }
        Ok(outcome)
    }
}

/// Presence for deployments that do not provide it.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoPresence;

impl PresenceReader for NoPresence {
    async fn last_online(
        &self,
        _users: &[RoxUserIdStr<'static>],
    ) -> anyhow::Result<Option<HashMap<String, DateTime<Utc>>>> {
        Ok(None)
    }
}

use super::*;
use crate::{
    models::{SupportClient, SupportOwner},
    ports::SupportChannelName,
};
use std::{collections::HashSet, sync::Mutex};

const CHANNEL: Uuid = Uuid::from_u128(1);
const OTHER_CHANNEL: Uuid = Uuid::from_u128(2);

fn user(name: &str) -> RoxUserIdStr<'static> {
    RoxUserIdStr::try_from_email(&format!("{name}@example.com")).unwrap()
}

/// One support channel, with its support user and two members.
#[derive(Default)]
struct Repo {
    account_fails: bool,
    accounts: Mutex<Vec<String>>,
    created: Mutex<Vec<String>>,
    renamed: Mutex<Vec<String>>,
}

fn team(id: u128, name: &str, slug: &str) -> SupportClient {
    SupportClient {
        owner: SupportOwner::Team(Uuid::from_u128(id)),
        name: name.into(),
        slug: slug.into(),
    }
}

impl SupportRepo for Repo {
    async fn list_channels(
        &self,
        _: &RoxUserIdStr<'_>,
        _: &RoxUserIdStr<'_>,
    ) -> anyhow::Result<Vec<SupportChannelSummary>> {
        Ok(vec![])
    }
    async fn is_support_channel(&self, channel_id: Uuid) -> anyhow::Result<bool> {
        Ok(channel_id == CHANNEL)
    }
    async fn channel_of_member(&self, member: &RoxUserIdStr<'_>) -> anyhow::Result<Option<Uuid>> {
        Ok((*member == user("ann")).then_some(CHANNEL))
    }
    async fn participants(&self, _: Uuid) -> anyhow::Result<Vec<RoxUserIdStr<'static>>> {
        Ok(vec![user("support"), user("ann"), user("ben")])
    }
    async fn mark_read(&self, _: Uuid, _: &RoxUserIdStr<'_>) -> anyhow::Result<()> {
        Ok(())
    }
    async fn record_reply(&self, _: Uuid, _: &RoxUserIdStr<'_>) -> anyhow::Result<()> {
        Ok(())
    }
    async fn ensure_account(&self, user: &RoxUserIdStr<'_>, name: &str) -> anyhow::Result<bool> {
        anyhow::ensure!(!self.account_fails, "no account");
        self.accounts.lock().unwrap().push(format!("{user} {name}"));
        Ok(true)
    }
    async fn clients_without_channel(
        &self,
        staff: &[RoxUserIdStr<'static>],
        _: i64,
    ) -> anyhow::Result<Vec<SupportClient>> {
        assert_eq!(staff, [user("olga"), user("support")]);
        Ok(vec![
            team(1, "Broken", "BROKEN"),
            team(2, "Acme", "ACME"),
            SupportClient {
                owner: SupportOwner::Person(user("sam").to_string()),
                name: "Sam Lee".into(),
                slug: "sam".into(),
            },
        ])
    }
    async fn create_channel(
        &self,
        client: &SupportClient,
        _: &RoxUserIdStr<'_>,
    ) -> anyhow::Result<Option<Uuid>> {
        anyhow::ensure!(client.slug != "BROKEN", "broken");
        self.created.lock().unwrap().push(client.channel_name());
        Ok(Some(CHANNEL))
    }
    async fn add_missing_members(&self, _: &RoxUserIdStr<'_>) -> anyhow::Result<u64> {
        Ok(3)
    }
    async fn channel_names(&self) -> anyhow::Result<Vec<SupportChannelName>> {
        Ok(vec![SupportChannelName {
            channel_id: CHANNEL,
            stored: "Служба поддержки x OLD".into(),
            client: team(3, "Renamed", "NEW"),
        }])
    }
    async fn rename_channel(&self, _: Uuid, name: &str) -> anyhow::Result<()> {
        self.renamed.lock().unwrap().push(name.into());
        Ok(())
    }
}

/// Seconds since each person was last connected.
struct Seen(Option<Vec<(&'static str, i64)>>, DateTime<Utc>);

impl PresenceReader for Seen {
    async fn last_online(
        &self,
        users: &[RoxUserIdStr<'static>],
    ) -> anyhow::Result<Option<HashMap<String, DateTime<Utc>>>> {
        Ok(self.0.as_ref().map(|seen| {
            seen.iter()
                .map(|(name, ago)| (user(name), self.1 - TimeDelta::seconds(*ago)))
                .filter(|(user, _)| users.contains(user))
                .map(|(user, at)| (user.to_string(), at))
                .collect()
        }))
    }
}

fn settings() -> SupportSettings {
    SupportSettings {
        support_user: user("support"),
        operators: HashSet::from([user("olga")]),
    }
}

fn desk(presence: Seen) -> SupportDeskService<Repo, Seen> {
    SupportDeskService::new(Some(settings()), Repo::default(), presence)
}

fn absent() -> Seen {
    Seen(None, Utc::now())
}

#[tokio::test]
async fn an_operator_opens_support_channels_and_nothing_else() {
    let desk = desk(absent());
    let channel = desk.open(&user("olga"), CHANNEL).await.unwrap();
    assert_eq!(*channel.support_user(), user("support"));
    assert!(matches!(
        desk.open(&user("olga"), OTHER_CHANNEL).await,
        Err(SupportError::NotFound)
    ));
}

#[tokio::test]
async fn members_and_strangers_cannot_act_as_support() {
    let desk = desk(absent());
    for name in ["ann", "support", "mallory"] {
        assert!(matches!(
            desk.open(&user(name), CHANNEL).await,
            Err(SupportError::NotFound)
        ));
        assert!(matches!(
            desk.list(&user(name)).await,
            Err(SupportError::NotFound)
        ));
    }
}

#[tokio::test]
async fn without_settings_nobody_is_support() {
    let desk = SupportDeskService::new(None, Repo::default(), NoPresence);
    assert_eq!(
        desk.viewer(&user("olga")).await.unwrap(),
        SupportViewer::default()
    );
    assert!(desk.open(&user("olga"), CHANNEL).await.is_err());
    assert!(desk.provision().await.is_err());
    let recipients = HashSet::from([user("support")]);
    assert_eq!(
        desk.notified(CHANNEL, None, recipients.clone()).await,
        recipients
    );
}

#[tokio::test]
async fn a_member_learns_their_channel_and_an_operator_learns_their_role() {
    let desk = desk(absent());
    let member = desk.viewer(&user("ann")).await.unwrap();
    assert_eq!(
        (member.is_operator, member.channel_id),
        (false, Some(CHANNEL))
    );
    assert!(desk.viewer(&user("olga")).await.unwrap().is_operator);
    assert_eq!(
        desk.viewer(&user("mallory")).await.unwrap(),
        SupportViewer::default()
    );
}

#[tokio::test]
async fn presence_is_for_the_channels_people_only() {
    let now = Utc::now();
    let desk = desk(Seen(
        Some(vec![("ann", 10), ("ben", 4000), ("olga", 20)]),
        now,
    ));
    for name in ["ann", "olga"] {
        let people = desk.participants(&user(name), CHANNEL, now).await.unwrap();
        let online: Vec<_> = people.iter().map(|person| person.online).collect();
        // Support is online because an operator is, and nothing names them.
        assert_eq!(online, [Some(true), Some(true), Some(false)]);
        assert!(people[0].is_support);
        assert!(
            people
                .iter()
                .all(|person| person.user_id != user("olga").to_string())
        );
    }
    assert!(matches!(
        desk.participants(&user("mallory"), CHANNEL, now).await,
        Err(SupportError::NotFound)
    ));
    assert!(matches!(
        desk.participants(&user("olga"), OTHER_CHANNEL, now).await,
        Err(SupportError::NotFound)
    ));
}

#[tokio::test]
async fn missing_presence_is_unknown_rather_than_offline() {
    let now = Utc::now();
    let people = desk(absent())
        .participants(&user("ann"), CHANNEL, now)
        .await
        .unwrap();
    assert!(people.iter().all(|person| person.online.is_none()));
}

#[tokio::test]
async fn operators_are_notified_in_place_of_the_support_user() {
    let desk = desk(absent());
    let recipients = HashSet::from([user("support"), user("ben")]);
    assert_eq!(
        desk.notified(CHANNEL, Some(&user("ann")), recipients.clone())
            .await,
        HashSet::from([user("olga"), user("ben")])
    );
    // An operator who wrote it as a member of that workspace is not told.
    assert_eq!(
        desk.notified(CHANNEL, Some(&user("olga")), recipients.clone())
            .await,
        HashSet::from([user("ben")])
    );
    assert_eq!(
        desk.notified(OTHER_CHANNEL, Some(&user("ann")), recipients.clone())
            .await,
        recipients
    );
}

#[tokio::test]
async fn provisioning_makes_the_account_passes_a_broken_client_and_follows_renames() {
    let desk = desk(absent());
    assert_eq!(
        desk.provision().await.unwrap(),
        ProvisionOutcome {
            created: 2,
            joined: 3,
            renamed: 1
        }
    );
    assert_eq!(
        *desk.repo.created.lock().unwrap(),
        ["Служба поддержки x ACME", "Служба поддержки x sam"]
    );
    assert_eq!(
        *desk.repo.accounts.lock().unwrap(),
        [format!("{} Служба поддержки Rox", user("support"))]
    );
    assert_eq!(
        *desk.repo.renamed.lock().unwrap(),
        ["Служба поддержки x NEW"]
    );
}

#[tokio::test]
async fn provisioning_refuses_without_the_support_account() {
    let repo = Repo {
        account_fails: true,
        ..Repo::default()
    };
    let desk = SupportDeskService::new(Some(settings()), repo, NoPresence);
    assert!(desk.provision().await.is_err());
    assert!(desk.repo.created.lock().unwrap().is_empty());
}

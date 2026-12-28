//! The use cases and workers over the real tables, with a scripted messenger.

use super::*;
use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use entity_access_core::models::{
    AccessLevel, Entity, EntityAccessAuth, EntityAccessReceipt, EntityPermission, EntityType,
    ViewAccessLevel,
};
use external_chat_core::{
    ports::SendRateLimiter, service::ExternalChatService, timeline::ExternalChatMessage,
};
use external_chat_outbound::pg::PgExternalChatRepository;
use messenger_bot_core::{
    bot::*,
    models::{BotAccount, BotState},
    provider::BotChatProvider,
    service::BotService,
    worker::BotWorker,
};
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_kms::{FakeKms, KmsKeyId, SecretString};
use rox_user_id::user_id::RoxUserIdStr;
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Arc, Mutex},
};
use tokio_util::sync::CancellationToken;

const ALICE: &str = "macro|alice@example.com";
const BOB: &str = "macro|bob@example.com";
const GROUP: &str = "-100";

/// A messenger that answers what the test queued.
#[derive(Default)]
struct Scripted {
    reads: Mutex<VecDeque<BotResult<Batch>>>,
    cursors: Mutex<Vec<Option<String>>>,
    answers: Mutex<VecDeque<BotError>>,
    sent: Mutex<Vec<String>>,
    stop: Mutex<CancellationToken>,
}

impl Scripted {
    /// Record a request and answer it: the next queued failure, or success.
    fn answer(&self, request: String) -> BotResult<SentMessage> {
        let mut sent = self.sent.lock().unwrap();
        sent.push(request);
        match self.answers.lock().unwrap().pop_front() {
            Some(error) => Err(error.into()),
            None => Ok(SentMessage {
                source_id: format!("sent-{}", sent.len()),
                sent_at: Utc::now(),
            }),
        }
    }
}

#[async_trait]
impl BotMessenger for Scripted {
    fn descriptor(&self) -> BotDescriptor {
        BotDescriptor {
            provider: ExternalChatProvider::Telegram,
            fields: vec![],
            capabilities: Capabilities {
                mutations: vec![Mutation::Edit, Mutation::Delete],
                text_limit_chars: Some(20),
                ..Capabilities::default()
            },
            lists_chats: false,
            reports_edits: true,
            reports_deletions: true,
        }
    }

    async fn identify(&self, fields: &ConnectFields) -> BotResult<BotIdentity> {
        let token = fields.require("token")?;
        Ok(BotIdentity {
            base_url: "https://messenger.test".to_owned(),
            id: "77".to_owned(),
            name: "Desk".to_owned(),
            username: None,
            reads_all_messages: Some(true),
            secret: SecretString::new(token.to_owned()),
        })
    }

    async fn poll(&self, bot: &BotConnection, request: PollRequest<'_>) -> BotResult<Batch> {
        assert_eq!(bot.secret.expose(), "secret");
        self.cursors
            .lock()
            .unwrap()
            .push(request.cursor.map(str::to_owned));
        let next = self.reads.lock().unwrap().pop_front();
        match next {
            Some(read) => read,
            None => {
                self.stop.lock().unwrap().cancel();
                std::future::pending().await
            }
        }
    }

    async fn send_text(
        &self,
        _: &BotConnection,
        chat: &str,
        text: &str,
        reply_to: Option<&str>,
    ) -> BotResult<SentMessage> {
        self.answer(format!("text {chat} {text} {reply_to:?}"))
    }

    async fn send_file(
        &self,
        _: &BotConnection,
        chat: &str,
        file: OutgoingFile,
        _: Option<&str>,
    ) -> BotResult<SentMessage> {
        self.answer(format!(
            "file {chat} {} {}",
            file.filename,
            file.bytes.len()
        ))
    }

    async fn edit_text(
        &self,
        _: &BotConnection,
        chat: &str,
        source_id: &str,
        text: &str,
    ) -> BotResult<()> {
        self.answer(format!("edit {chat} {source_id} {text}"))
            .map(|_| ())
    }

    async fn delete_message(
        &self,
        _: &BotConnection,
        chat: &str,
        source_id: &str,
    ) -> BotResult<()> {
        self.answer(format!("delete {chat} {source_id}"))
            .map(|_| ())
    }

    async fn download(&self, _: &BotConnection, locator: &str, _: usize) -> BotResult<Vec<u8>> {
        self.answer(format!("download {locator}"))
            .map(|_| b"hello".to_vec())
    }
}

struct Allow;

#[async_trait]
impl SendRateLimiter for Allow {
    async fn check(&self, _: &RoxUserIdStr<'_>) -> ExternalChatResult<()> {
        Ok(())
    }
}

/// DSS's composition over one pool.
struct Desk {
    pool: PgPool,
    messenger: Arc<Scripted>,
    bots: BotService,
    chats: ExternalChatService<BotChatProvider>,
    worker: BotWorker,
}

fn person(user: &str) -> RoxUserIdStr<'static> {
    user.to_owned().try_into().unwrap()
}

fn receipt(chat: Uuid) -> EntityAccessReceipt<ViewAccessLevel> {
    EntityAccessReceipt::try_new(
        EntityAccessAuth::Authenticated(ALICE.to_owned().try_into().unwrap()),
        Entity {
            entity_id: chat.to_string(),
            entity_type: EntityType::ExternalChat,
        },
        EntityPermission::AccessLevel {
            access_level: AccessLevel::Owner,
        },
    )
    .unwrap()
}

async fn desk(pool: PgPool) -> Desk {
    for id in [ALICE, BOB] {
        let email = id.trim_start_matches("macro|");
        let rox_user = Uuid::now_v7();
        sqlx::query!(
            "INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES ($1, $2, $3, $2)",
            rox_user,
            id,
            email
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query!(
            r#"INSERT INTO "User" (id, email, rox_user_id) VALUES ($1, $2, $3)"#,
            id,
            email,
            rox_user
        )
        .execute(&pool)
        .await
        .unwrap();
    }
    let messenger = Arc::new(Scripted::default());
    let messengers = Messengers::new([messenger.clone() as Arc<dyn BotMessenger>]);
    let repository = Arc::new(PgBotRepository::new(pool.clone()));
    let cipher = Arc::new(crate::kms::KmsTokenCipher::new(
        FakeKms::new(),
        KmsKeyId::new("alias/test".to_owned()).unwrap(),
    ));
    Desk {
        bots: BotService::new(messengers.clone(), repository.clone(), cipher.clone()),
        chats: ExternalChatService::new(
            Arc::new(BotChatProvider::new(messengers.clone(), repository.clone())),
            Arc::new(PgExternalChatRepository::new(pool.clone())),
            Arc::new(Allow),
        ),
        worker: BotWorker::new(messengers, repository, cipher),
        messenger,
        pool,
    }
}

impl Desk {
    async fn connect(&self, user: &str) -> ExternalChatResult<BotAccount> {
        self.bots
            .connect(
                &person(user),
                ExternalChatProvider::Telegram,
                &ConnectFields::new(BTreeMap::from([(
                    "token".to_owned(),
                    " secret ".to_owned(),
                )])),
                SendAuthority::Human,
            )
            .await
    }

    /// One polling round over the queued reads.
    async fn read(&self, reads: Vec<BotResult<Batch>>) {
        sqlx::query!("UPDATE messenger_bot_account SET next_poll_at = now()")
            .execute(&self.pool)
            .await
            .unwrap();
        *self.messenger.reads.lock().unwrap() = reads.into();
        let stop = CancellationToken::new();
        *self.messenger.stop.lock().unwrap() = stop.clone();
        for poll in self.worker.claim_polls(10).await.unwrap() {
            self.worker.poll(poll, &stop).await.unwrap();
        }
    }

    async fn events(&self, cursor: &str, events: Vec<BotEvent>) {
        self.read(vec![Ok(Batch {
            events,
            next_cursor: Some(cursor.to_owned()),
        })])
        .await;
    }

    /// Alice's bot, connected, with its group added.
    async fn added(&self) -> ChatRef {
        self.connect(ALICE).await.unwrap();
        self.events("1", vec![group("Sales")]).await;
        self.add().await.unwrap()
    }

    async fn add(&self) -> ExternalChatResult<ChatRef> {
        let chats = self
            .bots
            .chats(&person(ALICE), ExternalChatProvider::Telegram)
            .await?;
        self.chats
            .add(
                &person(ALICE),
                &AddChat {
                    provider: ExternalChatProvider::Telegram,
                    remote_id: chats[0].remote_id.clone(),
                    kind: ExternalChatKind::Group,
                },
                SendAuthority::Human,
            )
            .await
    }

    async fn send(
        &self,
        chat: &ChatRef,
        message: ReplyContent,
    ) -> ExternalChatResult<SendProgress> {
        self.chats
            .send_reply(
                &receipt(chat.id),
                &SendReply {
                    idempotency_key: Uuid::now_v7(),
                    message,
                    reply_to: None,
                    user_confirmation: None,
                },
                SendAuthority::Human,
            )
            .await
    }

    /// Dispatch what waits; returns how many sends were claimed.
    async fn dispatch(&self) -> usize {
        let sends = self.worker.claim_sends(16).await.unwrap();
        for send in &sends {
            self.worker.send(send).await.unwrap();
        }
        sends.len()
    }

    async fn messages(&self, chat: &ChatRef) -> Vec<ExternalChatMessage> {
        self.chats
            .messages(&receipt(chat.id), None, None)
            .await
            .unwrap()
            .messages
    }

    async fn state(&self, send: Uuid) -> (String, Option<String>) {
        let row = sqlx::query!(
            "SELECT state, error_code FROM messenger_bot_send WHERE id = $1",
            send
        )
        .fetch_one(&self.pool)
        .await
        .unwrap();
        (row.state, row.error_code)
    }
}

fn group(title: &str) -> BotEvent {
    BotEvent::Chat {
        id: GROUP.to_owned(),
        kind: ExternalChatKind::Group,
        title: title.to_owned(),
        can_post: Some(true),
        at: Utc::now(),
    }
}

fn written(id: &str, text: &str, sent_at: DateTime<Utc>) -> BotMessage {
    BotMessage {
        chat: GROUP.to_owned(),
        source_id: id.to_owned(),
        sender: BotPerson {
            id: "5".to_owned(),
            name: Some("Ann".to_owned()),
        },
        text: text.to_owned(),
        sent_at,
        reply_to: None,
        forwarded: false,
        files: vec![],
    }
}

fn text(text: &str) -> ReplyContent {
    ReplyContent::Text {
        text: text.to_owned(),
        mentions: vec![],
    }
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn only_added_chats_keep_messages_and_only_from_then_on(pool: PgPool) {
    let desk = desk(pool).await;
    desk.connect(ALICE).await.unwrap();
    let now = Utc::now();
    desk.events(
        "1",
        vec![
            group("Sales"),
            BotEvent::Message(written("1", "Early", now)),
        ],
    )
    .await;
    let chat = desk.add().await.unwrap();
    desk.events(
        "2",
        vec![
            BotEvent::Message(written("2", "Backlog", now - Duration::hours(1))),
            BotEvent::Message(written("3", "Hello", Utc::now())),
            BotEvent::Message(written("3", "Hello", Utc::now())),
        ],
    )
    .await;
    let messages = desk.messages(&chat).await;
    let bodies: Vec<_> = messages
        .iter()
        .map(|message| message.body.as_str())
        .collect();
    assert_eq!(bodies, ["Hello"]);
    // Each read continued after the batch stored before it.
    assert_eq!(
        *desk.messenger.cursors.lock().unwrap(),
        [
            None,
            Some("1".to_owned()),
            Some("1".to_owned()),
            Some("2".to_owned())
        ]
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn edits_and_deletions_reach_the_stored_message(pool: PgPool) {
    let desk = desk(pool).await;
    let chat = desk.added().await;
    let now = Utc::now();
    desk.events(
        "2",
        vec![
            BotEvent::Message(written("1", "One", now)),
            BotEvent::Message(written("2", "Two", now)),
            BotEvent::Edited {
                chat: GROUP.to_owned(),
                source_id: "1".to_owned(),
                text: "One, edited".to_owned(),
                at: now + Duration::seconds(2),
            },
            BotEvent::Edited {
                chat: GROUP.to_owned(),
                source_id: "1".to_owned(),
                text: "An older edit".to_owned(),
                at: now + Duration::seconds(1),
            },
            BotEvent::Deleted {
                chat: GROUP.to_owned(),
                source_id: "2".to_owned(),
                at: now,
            },
        ],
    )
    .await;
    let messages = desk.messages(&chat).await;
    assert!(messages.iter().any(|message| message.body == "One, edited"));
    assert!(messages.iter().all(|message| message.body != "Two"));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_send_is_dispatched_once_and_becomes_the_owners_message(pool: PgPool) {
    let desk = desk(pool).await;
    let chat = desk.added().await;
    let send = desk.send(&chat, text("Hi")).await.unwrap();
    assert_eq!(desk.dispatch().await, 1);
    assert_eq!(desk.dispatch().await, 0);
    assert_eq!(desk.state(send.id).await.0, "accepted");
    // The bot's own event about the message changes nothing.
    let mut own = written("sent-1", "Hi", Utc::now());
    own.sender.id = "77".to_owned();
    desk.events("2", vec![BotEvent::Message(own)]).await;
    let messages = desk.messages(&chat).await;
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].body, "Hi");

    desk.send(
        &chat,
        ReplyContent::Mutation {
            message_id: messages[0].id,
            operation: Mutation::Edit,
            text: Some("Hi all".to_owned()),
        },
    )
    .await
    .unwrap();
    assert_eq!(desk.dispatch().await, 1);
    assert_eq!(desk.messages(&chat).await[0].body, "Hi all");
    assert_eq!(
        *desk.messenger.sent.lock().unwrap(),
        ["text -100 Hi None", "edit -100 sent-1 Hi all"]
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn only_a_send_the_messenger_did_not_see_is_repeated(pool: PgPool) {
    let desk = desk(pool).await;
    let chat = desk.added().await;
    let first = desk.send(&chat, text("One")).await.unwrap();
    let second = desk.send(&chat, text("Two")).await.unwrap();
    let limited = BotError::RateLimited {
        retry_after: std::time::Duration::ZERO,
    };
    desk.messenger
        .answers
        .lock()
        .unwrap()
        .extend([limited, BotError::Unclear]);
    // The second waits for the first, which is repeated after the pause.
    assert_eq!(desk.dispatch().await, 1);
    assert_eq!(desk.state(first.id).await.0, "pending");
    assert_eq!(desk.dispatch().await, 1);
    assert_eq!(desk.state(first.id).await.0, "unknown");
    assert_eq!(desk.dispatch().await, 1);
    assert_eq!(desk.state(second.id).await.0, "accepted");
    assert_eq!(desk.dispatch().await, 0);
    assert_eq!(desk.messages(&chat).await.len(), 1);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_claim_without_an_outcome_becomes_unknown(pool: PgPool) {
    let desk = desk(pool).await;
    let chat = desk.added().await;
    let send = desk.send(&chat, text("One")).await.unwrap();
    assert_eq!(desk.worker.claim_sends(16).await.unwrap().len(), 1);
    sqlx::query!("UPDATE messenger_bot_send SET claimed_until = now() - interval '1 second'")
        .execute(&desk.pool)
        .await
        .unwrap();
    assert_eq!(desk.dispatch().await, 0);
    assert_eq!(desk.state(send.id).await.0, "unknown");
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn the_messengers_text_limit_is_checked_before_sending(pool: PgPool) {
    let desk = desk(pool).await;
    let chat = desk.added().await;
    let error = desk.send(&chat, text(&"я".repeat(21))).await.unwrap_err();
    assert!(matches!(
        error.current_context(),
        ExternalChatError::Invalid(_)
    ));
    desk.send(&chat, text(&"я".repeat(20))).await.unwrap();
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_refused_token_signs_the_bot_out_and_forgets_it(pool: PgPool) {
    let desk = desk(pool).await;
    let chat = desk.added().await;
    let send = desk.send(&chat, text("One")).await.unwrap();
    desk.read(vec![Err(BotError::Unauthorized.into())]).await;
    let bots = desk.bots.bots(&person(ALICE)).await.unwrap();
    assert_eq!(bots.accounts[0].state, BotState::SignedOut);
    let tokens = sqlx::query_scalar!(
        r#"SELECT count(token_ciphertext) AS "count!" FROM messenger_bot_account"#
    )
    .fetch_one(&desk.pool)
    .await
    .unwrap();
    assert_eq!(tokens, 0);
    assert_eq!(
        desk.state(send.id).await,
        ("failed".to_owned(), Some("token_refused".to_owned()))
    );
    assert!(desk.send(&chat, text("Two")).await.is_err());
    // The same bot connected again continues in the same chat.
    desk.connect(ALICE).await.unwrap();
    desk.events(
        "9",
        vec![BotEvent::Message(written("9", "Back", Utc::now()))],
    )
    .await;
    assert_eq!(desk.messages(&chat).await.len(), 1);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_failed_read_is_reported_and_read_again_later(pool: PgPool) {
    let desk = desk(pool).await;
    desk.connect(ALICE).await.unwrap();
    desk.read(vec![Err(BotError::InUse.into())]).await;
    let account = desk.bots.bots(&person(ALICE)).await.unwrap().accounts;
    assert_eq!(account[0].state, BotState::Connected);
    assert_eq!(account[0].last_error.as_deref(), Some("bot_in_use"));
    assert!(desk.worker.claim_polls(10).await.unwrap().is_empty());
    desk.events("1", vec![]).await;
    let account = desk.bots.bots(&person(ALICE)).await.unwrap().accounts;
    assert_eq!(account[0].last_error, None);
    assert!(account[0].last_synced_at.is_some());
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_account_has_one_reader_and_a_late_one_stores_nothing(pool: PgPool) {
    let desk = desk(pool).await;
    let account = desk.connect(ALICE).await.unwrap();
    let late = desk.worker.claim_polls(10).await.unwrap();
    assert!(desk.worker.claim_polls(10).await.unwrap().is_empty());
    sqlx::query!("UPDATE messenger_bot_account SET next_poll_at = now()")
        .execute(&desk.pool)
        .await
        .unwrap();
    assert_eq!(desk.worker.claim_polls(10).await.unwrap().len(), 1);
    let repository = PgBotRepository::new(desk.pool.clone());
    let error = repository
        .store_events(
            &late[0],
            &Batch {
                events: vec![group("Sales")],
                next_cursor: Some("1".to_owned()),
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(error.current_context(), ExternalChatError::Fenced));
    assert!(repository.load_chats(account.id).await.unwrap().is_empty());
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_bot_belongs_to_one_person_and_only_a_person_connects_it(pool: PgPool) {
    let desk = desk(pool).await;
    let account = desk.connect(ALICE).await.unwrap();
    assert!(matches!(
        desk.connect(BOB).await.unwrap_err().current_context(),
        ExternalChatError::Conflict
    ));
    assert!(matches!(
        desk.bots
            .disconnect(
                &person(ALICE),
                ExternalChatProvider::Telegram,
                account.generation,
                SendAuthority::Automation
            )
            .await
            .unwrap_err()
            .current_context(),
        ExternalChatError::Forbidden
    ));
    desk.bots
        .disconnect(
            &person(ALICE),
            ExternalChatProvider::Telegram,
            account.generation,
            SendAuthority::Human,
        )
        .await
        .unwrap();
    desk.connect(BOB).await.unwrap();
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_disconnected_bot_keeps_the_added_chat_and_forgets_the_others(pool: PgPool) {
    let desk = desk(pool).await;
    let chat = desk.added().await;
    desk.events(
        "2",
        vec![
            BotEvent::Message(written("1", "Hello", Utc::now())),
            BotEvent::Chat {
                id: "-200".to_owned(),
                kind: ExternalChatKind::Group,
                title: "Never added".to_owned(),
                can_post: None,
                at: Utc::now(),
            },
        ],
    )
    .await;
    let account = desk
        .bots
        .bots(&person(ALICE))
        .await
        .unwrap()
        .accounts
        .remove(0);
    desk.bots
        .disconnect(
            &person(ALICE),
            ExternalChatProvider::Telegram,
            account.generation,
            SendAuthority::Human,
        )
        .await
        .unwrap();
    assert_eq!(desk.messages(&chat).await.len(), 1);
    let repository = PgBotRepository::new(desk.pool.clone());
    let kept = repository.load_chats(account.id).await.unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].chat_id, Some(chat.id));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_chat_follows_its_new_id_and_a_bot_that_left_cannot_write(pool: PgPool) {
    let desk = desk(pool).await;
    let chat = desk.added().await;
    desk.events(
        "2",
        vec![BotEvent::Moved {
            from: GROUP.to_owned(),
            to: "-100200".to_owned(),
        }],
    )
    .await;
    let mut message = written("1", "Moved", Utc::now());
    message.chat = "-100200".to_owned();
    desk.events("3", vec![BotEvent::Message(message)]).await;
    assert_eq!(desk.messages(&chat).await.len(), 1);
    desk.events(
        "4",
        vec![BotEvent::Left {
            chat: "-100200".to_owned(),
        }],
    )
    .await;
    assert!(desk.send(&chat, text("Hi")).await.is_err());
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn detaching_stops_reading_and_adding_again_starts_a_new_chat(pool: PgPool) {
    let desk = desk(pool).await;
    let chat = desk.added().await;
    let send = desk.send(&chat, text("Hi")).await.unwrap();
    desk.chats
        .detach(&receipt(chat.id), SendAuthority::Human)
        .await
        .unwrap();
    assert_eq!(
        desk.state(send.id).await,
        ("failed".to_owned(), Some("chat_detached".to_owned()))
    );
    desk.events(
        "2",
        vec![BotEvent::Message(written("1", "Late", Utc::now()))],
    )
    .await;
    assert!(desk.messages(&chat).await.is_empty());
    let again = desk.add().await.unwrap();
    assert_ne!(again.id, chat.id);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_file_is_downloaded_for_import_and_an_unsupported_one_is_not(pool: PgPool) {
    let desk = desk(pool).await;
    let chat = desk.added().await;
    let file = |mime: &str, locator: &str| RemoteFile {
        locator: locator.to_owned(),
        mime: mime.to_owned(),
        filename: "note".to_owned(),
        size: 0,
        shape: MediaShape::default(),
        presentation: None,
    };
    let mut message = written("1", "", Utc::now());
    message.files = vec![
        file("text/plain", "a"),
        file("application/x-tgsticker", "b"),
    ];
    desk.events("2", vec![BotEvent::Message(message)]).await;
    let downloads = desk.worker.claim_downloads(4).await.unwrap();
    assert_eq!(downloads.len(), 1);
    assert!(desk.worker.claim_downloads(4).await.unwrap().is_empty());
    desk.worker.download(&downloads[0]).await.unwrap();
    let states = sqlx::query_scalar!(
        "SELECT state FROM external_chat_attachment WHERE chat_id = $1 ORDER BY ordinal",
        chat.id
    )
    .fetch_all(&desk.pool)
    .await
    .unwrap();
    assert_eq!(states, ["downloaded", "failed"]);
    let bytes = sqlx::query_scalar!("SELECT bytes FROM external_chat_media_blob")
        .fetch_one(&desk.pool)
        .await
        .unwrap();
    assert_eq!(bytes, b"hello");
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_send_given_back_after_a_reconnect_does_not_hold_up_the_next(pool: PgPool) {
    let desk = desk(pool).await;
    let chat = desk.added().await;
    let first = desk.send(&chat, text("One")).await.unwrap();
    let claimed = desk.worker.claim_sends(16).await.unwrap();
    desk.connect(ALICE).await.unwrap();
    let second = desk.send(&chat, text("Two")).await.unwrap();
    desk.messenger
        .answers
        .lock()
        .unwrap()
        .push_back(BotError::Unreachable);
    desk.worker.send(&claimed[0]).await.unwrap();
    assert_eq!(
        desk.state(first.id).await,
        ("failed".to_owned(), Some("account_disconnected".to_owned()))
    );
    assert_eq!(desk.dispatch().await, 1);
    assert_eq!(desk.state(second.id).await.0, "accepted");
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_send_given_back_after_its_chat_was_detached_does_not_wait(pool: PgPool) {
    let desk = desk(pool).await;
    let chat = desk.added().await;
    let send = desk.send(&chat, text("One")).await.unwrap();
    let claimed = desk.worker.claim_sends(16).await.unwrap();
    desk.chats
        .detach(&receipt(chat.id), SendAuthority::Human)
        .await
        .unwrap();
    desk.messenger
        .answers
        .lock()
        .unwrap()
        .push_back(BotError::Unreachable);
    desk.worker.send(&claimed[0]).await.unwrap();
    assert_eq!(
        desk.state(send.id).await,
        ("failed".to_owned(), Some("chat_detached".to_owned()))
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_event_that_cannot_be_stored_does_not_hold_up_the_others(pool: PgPool) {
    let desk = desk(pool).await;
    let chat = desk.added().await;
    let mut file = written("2", "a\0b", Utc::now());
    file.files = vec![RemoteFile {
        locator: "x".repeat(9000),
        mime: "text/plain".to_owned(),
        filename: "note".to_owned(),
        size: 1,
        shape: MediaShape::default(),
        presentation: None,
    }];
    desk.events(
        "2",
        vec![
            BotEvent::Message(written(&"1".repeat(300), "Unstorable", Utc::now())),
            BotEvent::Message(file),
        ],
    )
    .await;
    let bodies: Vec<_> = desk
        .messages(&chat)
        .await
        .into_iter()
        .map(|message| message.body)
        .collect();
    assert_eq!(bodies, ["ab"]);
    let cursor = sqlx::query_scalar!("SELECT poll_cursor FROM messenger_bot_account")
        .fetch_one(&desk.pool)
        .await
        .unwrap();
    assert_eq!(cursor.as_deref(), Some("2"));
}

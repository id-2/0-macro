use super::*;
use messenger_bot_core::bot::{AddedChat, BotEvent, UNKNOWN_MIME};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use uuid::Uuid;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path, query_param},
};

async fn vk_teams() -> (MockServer, VkTeamsMessenger, BotConnection) {
    let server = MockServer::start().await;
    let bot = BotConnection {
        account_id: Uuid::now_v7(),
        provider: ExternalChatProvider::VkTeams,
        base_url: format!("{}/bot/v1", server.uri()),
        bot_id: "77".to_owned(),
        secret: SecretString::new("secret".to_owned()),
    };
    (server, VkTeamsMessenger::new(PublicWeb::local()), bot)
}

fn answer(verb: &str, name: &str, body: Value) -> Mock {
    Mock::given(method(verb))
        .and(path(format!("/bot/v1/{name}")))
        .and(query_param("token", "secret"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
}

fn fields(server: &str) -> ConnectFields {
    ConnectFields::new(BTreeMap::from([
        ("server_url".to_owned(), server.to_owned()),
        ("token".to_owned(), "secret".to_owned()),
    ]))
}

#[tokio::test]
async fn a_bot_is_identified_on_the_entered_server() {
    let (server, messenger, _) = vk_teams().await;
    answer(
        "GET",
        "self/get",
        json!({ "ok": true, "userId": "77", "nick": "desk_bot", "firstName": "Desk" }),
    )
    .up_to_n_times(1)
    .mount(&server)
    .await;
    let bot = messenger.identify(&fields(&server.uri())).await.unwrap();
    assert_eq!(bot.base_url, format!("{}/bot/v1", server.uri()));
    answer(
        "GET",
        "self/get",
        json!({ "ok": false, "description": "Invalid token" }),
    )
    .mount(&server)
    .await;
    let error = messenger
        .identify(&fields(&format!("{}/bot/v1/", server.uri())))
        .await
        .err()
        .unwrap();
    assert_eq!(*error.current_context(), BotError::Unauthorized);
}

#[tokio::test]
async fn events_are_read_after_the_last_one() {
    let (server, messenger, bot) = vk_teams().await;
    let chat = json!({ "chatId": "1@chat", "type": "group", "title": "Sales" });
    Mock::given(method("GET"))
        .and(path("/bot/v1/events/get"))
        .and(query_param("lastEventId", "4"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "ok": true, "events": [
            { "eventId": 5, "type": "newMessage", "payload": {
                "msgId": "m1", "chat": chat, "timestamp": 1_700_000_000,
                "from": { "userId": "ann@example.com", "firstName": "Ann", "lastName": "Lee" },
                "text": "Hi @[bob@example.com]",
                "parts": [
                    { "type": "mention", "payload": { "userId": "bob@example.com", "firstName": "Bob" } },
                    { "type": "reply", "payload": { "message": { "msgId": "m0", "text": "Ready?" } } },
                    { "type": "file", "payload": { "fileId": "f1", "caption": "The plan" } },
                    { "type": "hologram", "payload": {} } ] } },
            { "eventId": 6, "type": "editedMessage", "payload": { "msgId": "m1", "chat": chat, "timestamp": 1_700_000_000, "editedTimestamp": 1_700_000_005, "text": "Hello" } },
            { "eventId": 7, "type": "deletedMessage", "payload": { "msgId": "m1", "chat": chat, "timestamp": 1_700_000_009 } },
            { "eventId": 8, "type": "leftChatMembers", "payload": { "chat": chat, "leftMembers": [{ "userId": "77" }] } },
            { "eventId": 9, "type": "pinnedMessage", "payload": {} }
        ] })))
        .mount(&server)
        .await;
    answer("GET", "files/getInfo", json!({ "ok": true, "type": "application", "size": 12, "filename": "plan.pdf", "url": "https://files.example/f1" }))
        .mount(&server)
        .await;
    let batch = messenger
        .poll(
            &bot,
            PollRequest {
                cursor: Some("4"),
                added: &[AddedChat {
                    id: "1@chat".to_owned(),
                    since: Utc::now(),
                }],
                wait: Duration::from_secs(1),
            },
        )
        .await
        .unwrap();
    assert_eq!(batch.next_cursor.as_deref(), Some("9"));
    let [
        BotEvent::Chat { title, .. },
        BotEvent::Message(message),
        BotEvent::Edited { text, .. },
        BotEvent::Deleted { .. },
        BotEvent::Left { .. },
    ] = batch.events.as_slice()
    else {
        panic!("{:?}", batch.events);
    };
    assert_eq!((title.as_str(), text.as_str()), ("Sales", "Hello"));
    assert_eq!(message.text, "Hi @Bob\nThe plan");
    assert_eq!(message.reply_to.as_deref(), Some("m0"));
    assert_eq!(message.files[0].mime, "application/pdf");
    assert_eq!(message.files[0].locator, "f1");
}

#[tokio::test]
async fn a_file_whose_name_is_unreadable_does_not_hold_the_rest() {
    let (server, messenger, bot) = vk_teams().await;
    answer(
        "GET",
        "events/get",
        json!({ "ok": true, "events": [{ "eventId": 1, "type": "newMessage", "payload": {
            "msgId": "m1", "chat": { "chatId": "1@chat", "type": "group", "title": "Sales" },
            "timestamp": 1_700_000_000, "from": { "userId": "ann@example.com", "firstName": "Ann" },
            "parts": [{ "type": "file", "payload": { "fileId": "f1" } }] } }] }),
    )
    .mount(&server)
    .await;
    Mock::given(method("GET"))
        .and(path("/bot/v1/files/getInfo"))
        .respond_with(ResponseTemplate::new(429))
        .mount(&server)
        .await;
    let batch = messenger
        .poll(
            &bot,
            PollRequest {
                cursor: None,
                added: &[AddedChat {
                    id: "1@chat".to_owned(),
                    since: Utc::now(),
                }],
                wait: Duration::from_secs(1),
            },
        )
        .await
        .unwrap();
    let Some(BotEvent::Message(message)) = batch.events.last() else {
        panic!("{:?}", batch.events);
    };
    assert_eq!(message.files[0].mime, UNKNOWN_MIME);
}

#[tokio::test]
async fn texts_and_files_are_sent() {
    let (server, messenger, bot) = vk_teams().await;
    Mock::given(method("GET"))
        .and(path("/bot/v1/messages/sendText"))
        .and(query_param("chatId", "1@chat"))
        .and(query_param("text", "Привет"))
        .and(query_param("replyMsgId", "m1"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({ "ok": true, "msgId": "m2" })),
        )
        .mount(&server)
        .await;
    answer(
        "POST",
        "messages/sendFile",
        json!({ "ok": true, "msgId": "m3", "fileId": "f" }),
    )
    .mount(&server)
    .await;
    let text = messenger
        .send_text(&bot, "1@chat", "Привет", Some("m1"))
        .await
        .unwrap();
    let file = OutgoingFile {
        kind: external_chat_core::models::MediaKind::Document,
        mime: "application/pdf".to_owned(),
        filename: "a.pdf".to_owned(),
        bytes: vec![1],
        caption: None,
    };
    let file = messenger
        .send_file(&bot, "1@chat", file, None)
        .await
        .unwrap();
    assert_eq!(
        (text.source_id.as_str(), file.source_id.as_str()),
        ("m2", "m3")
    );
}

#[tokio::test]
async fn a_refusal_with_status_200_is_a_refusal() {
    let (server, messenger, bot) = vk_teams().await;
    answer("GET", "messages/deleteMessages", json!({ "ok": true }))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    messenger
        .delete_message(&bot, "1@chat", "m1")
        .await
        .unwrap();
    answer(
        "GET",
        "messages/deleteMessages",
        json!({ "ok": false, "description": "Permission denied" }),
    )
    .mount(&server)
    .await;
    let error = messenger
        .delete_message(&bot, "1@chat", "m1")
        .await
        .unwrap_err();
    assert!(matches!(error.current_context(), BotError::Rejected { .. }));
}

#[tokio::test]
async fn a_file_is_downloaded_from_its_address() {
    let (server, messenger, bot) = vk_teams().await;
    answer(
        "GET",
        "files/getInfo",
        json!({ "ok": true, "url": format!("{}/f1", server.uri()) }),
    )
    .mount(&server)
    .await;
    Mock::given(method("GET"))
        .and(path("/f1"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![7u8; 11]))
        .mount(&server)
        .await;
    assert_eq!(messenger.download(&bot, "f1", 11).await.unwrap().len(), 11);
    assert!(messenger.download(&bot, "f1", 10).await.is_err());
}

use super::*;
use external_chat_core::models::{ExternalChatKind, MediaKind};
use messenger_bot_core::bot::BotEvent;
use std::collections::BTreeMap;
use uuid::Uuid;
use wiremock::{
    Match, Mock, MockServer, ResponseTemplate,
    matchers::{any, body_partial_json, method, path},
};

async fn bitrix() -> (MockServer, Bitrix24Messenger, BotConnection) {
    let server = MockServer::start().await;
    let bot = BotConnection {
        account_id: Uuid::now_v7(),
        provider: ExternalChatProvider::Bitrix24,
        base_url: server.uri(),
        bot_id: "456".to_owned(),
        secret: SecretString::new(format!("{}/rest/1/abc123/", server.uri())),
    };
    (server, Bitrix24Messenger::new(PublicWeb::local()), bot)
}

fn answer(name: &str, status: u16, body: Value) -> Mock {
    answer_when(any(), name, status, body)
}

fn answer_when(when: impl Match + 'static, name: &str, status: u16, body: Value) -> Mock {
    Mock::given(method("POST"))
        .and(path(format!("/rest/1/abc123/{name}")))
        .and(when)
        .respond_with(ResponseTemplate::new(status).set_body_json(body))
}

fn fields(webhook: String) -> ConnectFields {
    ConnectFields::new(BTreeMap::from([("webhook_url".to_owned(), webhook)]))
}

#[tokio::test]
async fn connecting_registers_the_same_bot_each_time() {
    let (server, messenger, _) = bitrix().await;
    answer(
        "imbot.v2.Bot.register",
        200,
        json!({ "result": { "bot": { "id": 456, "code": "x", "type": "supervisor" }, "users": [] } }),
    )
    .mount(&server)
    .await;
    // With and without the last slash or a method someone copied along.
    for webhook in ["/rest/1/abc123", "/rest/1/abc123/"] {
        let bot = messenger
            .identify(&fields(format!("{}{webhook}", server.uri())))
            .await
            .unwrap();
        assert_eq!(
            (bot.id.as_str(), bot.reads_all_messages),
            ("456", Some(true))
        );
        assert!(!bot.base_url.contains("abc123"));
    }
    let bodies: Vec<Value> = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|request| request.body_json().unwrap())
        .collect();
    assert_eq!(bodies[0], bodies[1]);
    let refused = messenger
        .identify(&fields(format!("{}/company/", server.uri())))
        .await
        .err()
        .unwrap();
    assert!(matches!(refused.current_context(), BotError::Invalid(_)));
}

#[tokio::test]
async fn events_are_read_from_the_next_offset() {
    let (server, messenger, bot) = bitrix().await;
    let chat = json!({ "id": 5, "dialogId": "chat5", "name": "Sales", "type": "chat" });
    let user = json!({ "id": 7, "name": "Ann Lee", "bot": false });
    let written = |id: i64, author: i64, text: &str| {
        json!({ "bot": { "id": 456 }, "chat": chat, "user": user, "language": "en",
            "message": { "id": id, "chatId": 5, "authorId": author, "date": "2026-01-15T10:30:00+01:00", "text": text,
                "isSystem": author == 0, "uuid": null, "forward": null, "params": [] } })
    };
    let mut with_file = written(789, 7, "[b]Hi[/b]");
    with_file["message"]["params"] = json!({ "FILE_ID": ["31"], "REPLY_ID": "788" });
    let date = "2026-01-15T10:30:01+01:00";
    answer_when(body_partial_json(json!({ "botId": 456, "offset": 400 })), "imbot.v2.Event.get", 200, json!({ "result": { "nextOffset": 407, "hasMore": false, "events": [
        { "eventId": 400, "type": "ONIMBOTV2JOINCHAT", "date": date, "data": { "bot": { "id": 456 }, "dialogId": "chat5", "chat": chat, "user": user } },
        { "eventId": 401, "type": "ONIMBOTV2MESSAGEADD", "date": date, "data": with_file },
        { "eventId": 402, "type": "ONIMBOTV2MESSAGEADD", "date": date, "data": written(790, 456, "Mine") },
        { "eventId": 403, "type": "ONIMBOTV2MESSAGEADD", "date": date, "data": written(791, 0, "Ann joined") },
        { "eventId": 404, "type": "ONIMBOTV2MESSAGEUPDATE", "date": date, "data": written(789, 7, "Hello") },
        { "eventId": 405, "type": "ONIMBOTV2MESSAGEDELETE", "date": date, "data": { "messageId": 789, "chat": chat, "user": user } },
        { "eventId": 406, "type": "ONIMBOTV2REACTIONCHANGE", "date": date, "data": {} }
    ] } }))
        .mount(&server)
        .await;
    let request = PollRequest {
        cursor: Some("400"),
        added: &[],
        wait: Duration::from_secs(1),
    };
    let batch = messenger.poll(&bot, request).await.unwrap();
    assert_eq!(batch.next_cursor.as_deref(), Some("407"));
    let [
        BotEvent::Chat { title, kind, .. },
        BotEvent::Chat { .. },
        BotEvent::Message(message),
        BotEvent::Chat { .. },
        BotEvent::Edited { text, .. },
        BotEvent::Deleted { .. },
    ] = batch.events.as_slice()
    else {
        panic!("{:?}", batch.events);
    };
    assert_eq!((title.as_str(), *kind), ("Sales", ExternalChatKind::Group));
    assert_eq!((message.text.as_str(), text.as_str()), ("Hi", "Hello"));
    assert_eq!(message.reply_to.as_deref(), Some("788"));
    assert_eq!(message.files[0].locator, "31");
}

#[tokio::test]
async fn texts_and_files_are_sent_and_a_file_is_not_an_answer() {
    let (server, messenger, bot) = bitrix().await;
    answer_when(
        body_partial_json(
            json!({ "dialogId": "chat5", "fields": { "message": "Hi", "replyId": 9 } }),
        ),
        "imbot.v2.Chat.Message.send",
        200,
        json!({ "result": { "id": 10 } }),
    )
    .mount(&server)
    .await;
    answer_when(body_partial_json(json!({ "fields": { "content": "AQID", "message": "Look" } })), "imbot.v2.File.upload", 200, json!({ "result": { "file": { "id": 3 }, "messageId": 11, "chatId": 5, "dialogId": "chat5" } }))
        .mount(&server)
        .await;
    let text = messenger
        .send_text(&bot, "chat5", "Hi", Some("9"))
        .await
        .unwrap();
    assert_eq!(text.source_id, "10");
    let file = || OutgoingFile {
        kind: MediaKind::Image,
        mime: "image/png".to_owned(),
        filename: "a.png".to_owned(),
        bytes: vec![1, 2, 3],
        caption: Some("Look".to_owned()),
    };
    let sent = messenger.send_file(&bot, "chat5", file(), None).await;
    assert_eq!(sent.unwrap().source_id, "11");
    let refused = messenger.send_file(&bot, "chat5", file(), Some("9")).await;
    assert_eq!(
        refused.unwrap_err().current_context().code(),
        "file_reply_unsupported"
    );
}

#[tokio::test]
async fn refusals_say_whether_to_retry() {
    for (status, error, expected) in [
        (401, "NO_AUTH_FOUND", "token_refused"),
        (400, "BOT_OWNERSHIP_ERROR", "token_refused"),
        (403, "ACCESS_DENIED", "bot_not_allowed"),
        (503, "QUERY_LIMIT_EXCEEDED", "rate_limited"),
        (500, "INTERNAL_SERVER_ERROR", "messenger_unavailable"),
    ] {
        let (server, messenger, bot) = bitrix().await;
        answer(
            "imbot.v2.Chat.Message.delete",
            status,
            json!({ "error": error, "error_description": "" }),
        )
        .mount(&server)
        .await;
        let refused = messenger.delete_message(&bot, "chat5", "1").await;
        assert_eq!(refused.unwrap_err().current_context().code(), expected);
    }
}

#[tokio::test]
async fn a_file_is_downloaded_through_its_link() {
    let (server, messenger, bot) = bitrix().await;
    answer(
        "imbot.v2.File.download",
        200,
        json!({ "result": { "downloadUrl": format!("{}/file", server.uri()) } }),
    )
    .mount(&server)
    .await;
    Mock::given(method("GET"))
        .and(path("/file"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![7u8; 4]))
        .mount(&server)
        .await;
    assert_eq!(messenger.download(&bot, "31", 4).await.unwrap().len(), 4);
}

use super::*;
use external_chat_core::models::{ExternalChatKind, MediaPresentation};
use messenger_bot_core::bot::BotEvent;
use std::collections::BTreeMap;
use uuid::Uuid;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_partial_json, method, path},
};

const TOKEN_VALUE: &str = "77:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

async fn telegram() -> (MockServer, TelegramMessenger) {
    let server = MockServer::start().await;
    let messenger = TelegramMessenger {
        client: http::client().unwrap(),
        base_url: server.uri(),
    };
    (server, messenger)
}

fn bot() -> BotConnection {
    BotConnection {
        account_id: Uuid::now_v7(),
        provider: ExternalChatProvider::Telegram,
        base_url: String::new(),
        bot_id: "77".to_owned(),
        secret: SecretString::new(TOKEN_VALUE.to_owned()),
    }
}

async fn answer(server: &MockServer, name: &str, status: u16, body: Value) {
    Mock::given(method("POST"))
        .and(path(format!("/bot{TOKEN_VALUE}/{name}")))
        .respond_with(ResponseTemplate::new(status).set_body_json(body))
        .mount(server)
        .await;
}

fn fields(token: &str) -> ConnectFields {
    ConnectFields::new(BTreeMap::from([("token".to_owned(), token.to_owned())]))
}

fn wait() -> PollRequest<'static> {
    PollRequest {
        cursor: Some("10"),
        added: &[],
        wait: Duration::from_secs(1),
    }
}

#[tokio::test]
async fn a_bot_is_identified_by_its_token() {
    let (server, telegram) = telegram().await;
    answer(&server, "getMe", 200, json!({ "ok": true, "result": {
        "id": 77, "is_bot": true, "first_name": "Desk", "username": "desk_bot", "can_read_all_group_messages": false } })).await;
    answer(
        &server,
        "getWebhookInfo",
        200,
        json!({ "ok": true, "result": { "url": "", "pending_update_count": 0 } }),
    )
    .await;
    let bot = telegram.identify(&fields(TOKEN_VALUE)).await.unwrap();
    assert_eq!((bot.id.as_str(), bot.name.as_str()), ("77", "Desk"));
    assert_eq!(bot.reads_all_messages, Some(false));
    assert_eq!(bot.secret.expose(), TOKEN_VALUE);
}

#[tokio::test]
async fn a_bot_with_a_webhook_is_in_use() {
    let (server, telegram) = telegram().await;
    answer(
        &server,
        "getMe",
        200,
        json!({ "ok": true, "result": { "id": 77, "first_name": "Desk" } }),
    )
    .await;
    answer(
        &server,
        "getWebhookInfo",
        200,
        json!({ "ok": true, "result": { "url": "https://example.com/hook" } }),
    )
    .await;
    let error = telegram.identify(&fields(TOKEN_VALUE)).await.err().unwrap();
    assert_eq!(*error.current_context(), BotError::InUse);
}

#[tokio::test]
async fn something_that_is_not_a_token_is_never_sent() {
    let (server, telegram) = telegram().await;
    let error = telegram
        .identify(&fields("../../getMe"))
        .await
        .err()
        .unwrap();
    assert_eq!(*error.current_context(), BotError::Unauthorized);
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn updates_become_events_and_the_cursor_follows_the_last() {
    let (server, telegram) = telegram().await;
    let group = json!({ "id": -100, "type": "supergroup", "title": "Sales" });
    answer(&server, "getUpdates", 200, json!({ "ok": true, "result": [
        { "update_id": 10, "my_chat_member": { "chat": group, "date": 1000, "from": { "id": 5, "first_name": "Ann" },
            "old_chat_member": { "status": "left" }, "new_chat_member": { "status": "member" } } },
        { "update_id": 11, "message": { "message_id": 3, "date": 1001, "chat": group,
            "from": { "id": 5, "first_name": "Ann", "last_name": "Lee" }, "text": "Hello",
            "reply_to_message": { "message_id": 2 } } },
        { "update_id": 12, "message": { "message_id": 4, "date": 1002, "chat": group,
            "from": { "id": 5, "first_name": "Ann" }, "caption": "Look", "photo": [
                { "file_id": "small", "width": 90, "height": 60, "file_size": 10 },
                { "file_id": "large", "width": 900, "height": 600, "file_size": 1000 } ] } },
        { "update_id": 13, "edited_message": { "message_id": 3, "date": 1001, "edit_date": 1003, "chat": group,
            "from": { "id": 5, "first_name": "Ann" }, "text": "Hello all" } },
        { "update_id": 14, "message": { "message_id": 5, "date": 1004, "chat": group,
            "from": { "id": 5, "first_name": "Ann" }, "new_chat_title": "Sales 2" } },
        { "update_id": 15, "my_chat_member": { "chat": group, "date": 1005,
            "new_chat_member": { "status": "kicked" } } }
    ] })).await;
    let batch = telegram.poll(&bot(), wait()).await.unwrap();
    assert_eq!(batch.next_cursor.as_deref(), Some("16"));
    let names: Vec<_> = batch
        .events
        .iter()
        .map(|event| match event {
            BotEvent::Chat { kind, .. } => {
                assert_eq!(*kind, ExternalChatKind::Group);
                "chat"
            }
            BotEvent::Message(message) => {
                assert_eq!(message.sender.id, "5");
                "message"
            }
            BotEvent::Edited { text, .. } => {
                assert_eq!(text, "Hello all");
                "edited"
            }
            BotEvent::Left { .. } => "left",
            BotEvent::Moved { .. } | BotEvent::Deleted { .. } => "other",
        })
        .collect();
    assert_eq!(
        names,
        [
            "chat", "chat", "message", "chat", "message", "edited", "chat", "left"
        ]
    );
    let messages: Vec<_> = batch
        .events
        .iter()
        .filter_map(|event| match event {
            BotEvent::Message(message) => Some(message),
            _ => None,
        })
        .collect();
    assert_eq!(messages[0].reply_to.as_deref(), Some("-100:2"));
    assert_eq!(messages[0].sender.name.as_deref(), Some("Ann Lee"));
    assert_eq!(messages[1].text, "Look");
    assert_eq!(messages[1].files[0].locator, "large");
    assert_eq!(messages[1].files[0].mime, "image/jpeg");
}

#[tokio::test]
async fn files_keep_what_they_are() {
    let (server, telegram) = telegram().await;
    let chat = json!({ "id": 5, "type": "private", "first_name": "Ann" });
    let message = |id: i64, content: Value| {
        let mut message = json!({ "message_id": id, "date": 1000, "chat": chat, "from": { "id": 5, "first_name": "Ann" } });
        for (key, value) in content.as_object().unwrap() {
            message[key] = value.clone();
        }
        json!({ "update_id": id, "message": message })
    };
    answer(&server, "getUpdates", 200, json!({ "ok": true, "result": [
        message(1, json!({ "voice": { "file_id": "v", "duration": 4, "mime_type": "audio/ogg" } })),
        message(2, json!({ "animation": { "file_id": "a", "mime_type": "video/mp4" }, "document": { "file_id": "a" } })),
        message(3, json!({ "sticker": { "file_id": "s", "is_animated": true, "is_video": false, "width": 512, "height": 512 } })),
        message(4, json!({ "poll": { "question": "Lunch?", "options": [{ "text": "Yes" }, { "text": "No" }] } })),
    ] })).await;
    let batch = telegram.poll(&bot(), wait()).await.unwrap();
    let messages: Vec<_> = batch
        .events
        .into_iter()
        .filter_map(|event| match event {
            BotEvent::Message(message) => Some(message),
            _ => None,
        })
        .collect();
    let presentations: Vec<_> = messages
        .iter()
        .take(3)
        .map(|message| message.files[0].presentation)
        .collect();
    assert_eq!(
        presentations,
        [
            Some(MediaPresentation::VoiceNote),
            Some(MediaPresentation::Gif),
            Some(MediaPresentation::Sticker)
        ]
    );
    assert_eq!(messages[0].files[0].shape.duration_seconds, Some(4));
    assert_eq!(messages[3].text, "📊 Lunch?\n• Yes\n• No");
}

#[tokio::test]
async fn a_text_is_sent_as_a_reply() {
    let (server, telegram) = telegram().await;
    Mock::given(method("POST"))
        .and(path(format!("/bot{TOKEN_VALUE}/sendMessage")))
        .and(body_partial_json(json!({ "chat_id": -100, "text": "Hi",
            "reply_parameters": { "message_id": 3 } })))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({ "ok": true, "result": { "message_id": 9, "date": 1000, "chat": { "id": -100 } } }),
        ))
        .expect(1)
        .mount(&server)
        .await;
    let sent = telegram
        .send_text(&bot(), "-100", "Hi", Some("-100:3"))
        .await
        .unwrap();
    assert_eq!(sent.source_id, "-100:9");
}

#[tokio::test]
async fn a_message_from_before_the_group_moved_is_not_confused_with_a_new_one() {
    let (server, telegram) = telegram().await;
    let refused = telegram
        .delete_message(&bot(), "-100200", "-100:3")
        .await
        .unwrap_err();
    assert_eq!(refused.current_context().code(), "message_moved");
    assert!(server.received_requests().await.unwrap().is_empty());
    assert_eq!(reply_parameters(-100_200, Some("-100:3")), None);
}

#[tokio::test]
async fn an_update_of_another_shape_is_skipped() {
    let (server, telegram) = telegram().await;
    answer(&server, "getUpdates", 200, json!({ "ok": true, "result": [
        { "update_id": 10, "message": { "message_id": "three" } },
        { "update_id": 11, "message": { "message_id": 3, "date": 1001, "chat": { "id": 5, "type": "private" }, "text": "Hi" } }
    ] })).await;
    let batch = telegram.poll(&bot(), wait()).await.unwrap();
    assert_eq!(batch.next_cursor.as_deref(), Some("12"));
    assert_eq!(batch.events.len(), 2);
}

#[tokio::test]
async fn refusals_say_whether_to_retry() {
    for (status, body, expected) in [
        (
            401,
            json!({ "ok": false, "error_code": 401, "description": "Unauthorized" }),
            BotError::Unauthorized,
        ),
        (
            409,
            json!({ "ok": false, "error_code": 409, "description": "Conflict" }),
            BotError::InUse,
        ),
        (
            429,
            json!({ "ok": false, "error_code": 429, "description": "Too Many Requests", "parameters": { "retry_after": 7 } }),
            BotError::RateLimited {
                retry_after: Duration::from_secs(7),
            },
        ),
        (
            403,
            json!({ "ok": false, "error_code": 403, "description": "Forbidden: bot was kicked" }),
            BotError::Rejected {
                code: "bot_not_allowed",
            },
        ),
        (502, json!({}), BotError::Unclear),
    ] {
        let (server, telegram) = telegram().await;
        answer(&server, "sendMessage", status, body).await;
        let error = telegram
            .send_text(&bot(), "5", "Hi", None)
            .await
            .unwrap_err();
        assert_eq!(*error.current_context(), expected);
    }
}

#[tokio::test]
async fn an_unreachable_messenger_never_reveals_the_token() {
    let telegram = TelegramMessenger {
        client: http::client().unwrap(),
        base_url: "http://127.0.0.1:1".to_owned(),
    };
    let error = telegram
        .send_text(&bot(), "5", "Hi", None)
        .await
        .unwrap_err();
    assert_eq!(*error.current_context(), BotError::Unreachable);
    assert!(!format!("{error:?} {error}").contains(TOKEN_VALUE));
}

#[tokio::test]
async fn an_edit_of_a_file_changes_its_caption() {
    let (server, telegram) = telegram().await;
    answer(
        &server,
        "editMessageText",
        400,
        json!({ "ok": false, "error_code": 400,
        "description": "Bad Request: there is no text in the message to edit" }),
    )
    .await;
    answer(
        &server,
        "editMessageCaption",
        200,
        json!({ "ok": true, "result": true }),
    )
    .await;
    telegram.edit_text(&bot(), "5", "5:9", "New").await.unwrap();
}

#[tokio::test]
async fn a_file_is_downloaded_within_the_limit() {
    let (server, telegram) = telegram().await;
    answer(
        &server,
        "getFile",
        200,
        json!({ "ok": true, "result": { "file_id": "f", "file_path": "photos/file_1.jpg" } }),
    )
    .await;
    Mock::given(method("GET"))
        .and(path(format!("/file/bot{TOKEN_VALUE}/photos/file_1.jpg")))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![7u8; 100]))
        .mount(&server)
        .await;
    let bytes = telegram.download(&bot(), "f", 100).await.unwrap();
    assert_eq!(bytes.len(), 100);
    let error = telegram.download(&bot(), "f", 99).await.unwrap_err();
    assert_eq!(
        *error.current_context(),
        BotError::Rejected {
            code: "file_too_large"
        }
    );
}

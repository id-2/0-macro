use super::*;
use external_chat_core::models::MediaKind;
use messenger_bot_core::bot::BotEvent;
use std::collections::BTreeMap;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_partial_json, header, method, path, query_param},
};

async fn max() -> (MockServer, MaxMessenger) {
    let server = MockServer::start().await;
    let messenger = MaxMessenger {
        web: PublicWeb::local(),
        base_url: server.uri(),
        names: Mutex::default(),
    };
    (server, messenger)
}

fn bot() -> BotConnection {
    BotConnection {
        account_id: Uuid::now_v7(),
        provider: ExternalChatProvider::Max,
        base_url: String::new(),
        bot_id: "77".to_owned(),
        secret: SecretString::new("secret".to_owned()),
    }
}

fn answer(verb: &str, at: &str, body: Value) -> Mock {
    Mock::given(method(verb))
        .and(path(at))
        .and(header("authorization", "secret"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
}

fn message(mid: &str, body: Value) -> Value {
    let mut message = json!({
        "sender": { "user_id": 5, "first_name": "Ann", "last_name": "Lee", "is_bot": false },
        "recipient": { "chat_id": -100, "chat_type": "chat" },
        "timestamp": 1_700_000_000_000_i64,
        "body": { "mid": mid, "seq": 1, "text": null, "attachments": null }
    });
    for (key, value) in body.as_object().unwrap() {
        message["body"][key] = value.clone();
    }
    message
}

fn sent() -> Value {
    json!({ "message": message("mid.9", json!({ "text": "Hi" })) })
}

#[tokio::test]
async fn a_bot_with_a_webhook_is_in_use() {
    let (server, max) = max().await;
    answer(
        "GET",
        "/me",
        json!({ "user_id": 77, "first_name": "Desk", "username": "desk_bot", "is_bot": true }),
    )
    .mount(&server)
    .await;
    let fields = ConnectFields::new(BTreeMap::from([("token".to_owned(), "secret".to_owned())]));
    answer("GET", "/subscriptions", json!({ "subscriptions": [] }))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    assert_eq!(max.identify(&fields).await.unwrap().id, "77");
    answer(
        "GET",
        "/subscriptions",
        json!({ "subscriptions": [{ "url": "https://example.com/hook", "time": 1 }] }),
    )
    .mount(&server)
    .await;
    let error = max.identify(&fields).await.err().unwrap();
    assert_eq!(*error.current_context(), BotError::InUse);
}

#[tokio::test]
async fn updates_become_events_with_the_chats_name() {
    let (server, max) = max().await;
    let mut reply = message(
        "mid.2",
        json!({ "text": "Yes", "attachments": [
        { "type": "file", "payload": { "url": "https://files.example/1", "token": "t" }, "filename": "plan.pdf", "size": 12 },
        { "type": "video", "payload": { "url": "https://page.example", "token": "v/1" } },
        { "type": "hologram", "payload": {} } ] }),
    );
    reply["link"] =
        json!({ "type": "reply", "message": { "mid": "mid.1", "seq": 0, "text": "Ready?" } });
    answer("GET", "/updates", json!({ "marker": 42, "updates": [
        { "update_type": "bot_added", "timestamp": 1_700_000_000_000_i64, "chat_id": -100, "user": { "user_id": 5, "first_name": "Ann" }, "is_channel": false },
        { "update_type": "message_created", "timestamp": 1_700_000_000_000_i64, "message": reply },
        { "update_type": "message_edited", "timestamp": 1_700_000_001_000_i64, "message": message("mid.2", json!({ "text": "Yes!" })) },
        { "update_type": "message_removed", "timestamp": 1_700_000_002_000_i64, "message_id": "mid.2", "chat_id": -100, "user_id": 5 },
        { "update_type": "something_new", "timestamp": 1 },
        { "update_type": "bot_removed", "timestamp": 1_700_000_003_000_i64, "chat_id": -100, "user": { "user_id": 5, "first_name": "Ann" } }
    ] })).mount(&server).await;
    // Asked once for both events.
    answer(
        "GET",
        "/chats/-100",
        json!({ "chat_id": -100, "type": "chat", "status": "active", "title": "Sales" }),
    )
    .expect(1)
    .mount(&server)
    .await;
    let batch = max
        .poll(
            &bot(),
            PollRequest {
                cursor: Some("41"),
                added: &[],
                wait: Duration::from_secs(1),
            },
        )
        .await
        .unwrap();
    assert_eq!(batch.next_cursor.as_deref(), Some("42"));
    let [
        BotEvent::Chat { title, .. },
        BotEvent::Chat { .. },
        BotEvent::Message(written),
        BotEvent::Edited { text, .. },
        BotEvent::Deleted { source_id, .. },
        BotEvent::Left { .. },
    ] = batch.events.as_slice()
    else {
        panic!("{:?}", batch.events);
    };
    assert_eq!(
        (title.as_str(), text.as_str(), source_id.as_str()),
        ("Sales", "Yes!", "mid.2")
    );
    assert_eq!(written.reply_to.as_deref(), Some("mid.1"));
    assert_eq!(written.sender.name.as_deref(), Some("Ann Lee"));
    let files: Vec<_> = written
        .files
        .iter()
        .map(|file| (file.locator.as_str(), file.mime.as_str()))
        .collect();
    assert_eq!(
        files,
        [
            ("https://files.example/1", "application/pdf"),
            ("video:v/1", "video/mp4")
        ]
    );
}

#[tokio::test]
async fn a_file_is_posted_once_max_has_processed_it() {
    let (server, max) = max().await;
    Mock::given(method("POST"))
        .and(path("/uploads"))
        .and(query_param("type", "image"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "url": format!("{}/upload", server.uri()) })),
        )
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/upload"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "photos": { "1": { "token": "photo" } } })),
        )
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/messages"))
        .respond_with(
            ResponseTemplate::new(400).set_body_json(json!({ "code": "attachment.not.ready" })),
        )
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/messages"))
        .and(query_param("chat_id", "-100"))
        .and(body_partial_json(json!({ "text": "Look", "link": { "type": "reply", "mid": "mid.1" },
            "attachments": [{ "type": "image", "payload": { "photos": { "1": { "token": "photo" } } } }] })))
        .respond_with(ResponseTemplate::new(200).set_body_json(sent()))
        .expect(1)
        .mount(&server)
        .await;
    let file = OutgoingFile {
        kind: MediaKind::Image,
        mime: "image/png".to_owned(),
        filename: "a.png".to_owned(),
        bytes: vec![1, 2, 3],
        caption: Some("Look".to_owned()),
    };
    let message = max
        .send_file(&bot(), "-100", file, Some("mid.1"))
        .await
        .unwrap();
    assert_eq!(message.source_id, "mid.9");
}

#[tokio::test]
async fn a_failed_edit_is_refused_although_the_status_is_200() {
    let (server, max) = max().await;
    answer("PUT", "/messages", json!({ "success": true }))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    max.edit_text(&bot(), "-100", "mid.9", "New").await.unwrap();
    answer(
        "PUT",
        "/messages",
        json!({ "success": false, "code": "not.found" }),
    )
    .mount(&server)
    .await;
    let error = max
        .edit_text(&bot(), "-100", "mid.9", "New")
        .await
        .unwrap_err();
    assert!(matches!(error.current_context(), BotError::Rejected { .. }));
}

#[tokio::test]
async fn a_video_is_downloaded_through_its_token() {
    let (server, max) = max().await;
    answer(
        "GET",
        "/videos/v%2F1",
        json!({ "token": "v/1", "urls": {
        "mp4_1080": null, "mp4_720": null, "mp4_480": format!("{}/file.mp4", server.uri()) } }),
    )
    .mount(&server)
    .await;
    Mock::given(method("GET"))
        .and(path("/file.mp4"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![7u8; 10]))
        .mount(&server)
        .await;
    assert_eq!(
        max.download(&bot(), "video:v/1", 10).await.unwrap().len(),
        10
    );
}

#[tokio::test]
async fn refusals_say_whether_to_retry() {
    for (status, expected) in [
        (401, BotError::Unauthorized),
        (
            403,
            BotError::Rejected {
                code: "bot_not_allowed",
            },
        ),
        (
            429,
            BotError::RateLimited {
                retry_after: Duration::from_secs(5),
            },
        ),
        (503, BotError::Unclear),
    ] {
        let (server, max) = max().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(status))
            .mount(&server)
            .await;
        let error = max.send_text(&bot(), "-100", "Hi", None).await.unwrap_err();
        assert_eq!(*error.current_context(), expected);
    }
}

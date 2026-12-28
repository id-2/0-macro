use super::*;
use rox_kms::SecretString;
use serde_json::Value;
use wiremock::{
    Match, Mock, MockServer, Request, ResponseTemplate,
    matchers::{any, body_partial_json, header, method, path, query_param},
};

async fn lark() -> (MockServer, LarkMessenger, BotConnection) {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/open-apis/auth/v3/tenant_access_token/internal"))
        .and(body_partial_json(
            json!({ "app_id": "cli_1", "app_secret": "secret" }),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({ "code": 0, "msg": "ok", "tenant_access_token": "t-1", "expire": 7200 }),
        ))
        .expect(0..=1)
        .mount(&server)
        .await;
    let bot = BotConnection {
        account_id: Uuid::now_v7(),
        provider: ExternalChatProvider::Lark,
        base_url: server.uri(),
        bot_id: "cli_1".to_owned(),
        secret: SecretString::new(r#"{"app_id":"cli_1","app_secret":"secret"}"#.to_owned()),
    };
    let messenger = LarkMessenger::at(http::client().unwrap(), &server.uri());
    (server, messenger, bot)
}

fn answer(verb: &str, at: &str, data: Value) -> Mock {
    answer_when(any(), verb, at, data)
}

fn answer_when(when: impl Match + 'static, verb: &str, at: &str, data: Value) -> Mock {
    Mock::given(method(verb))
        .and(path(format!("/open-apis/{at}")))
        .and(header("authorization", "Bearer t-1"))
        .and(when)
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "code": 0, "msg": "success", "data": data })),
        )
}

fn fields(secret: &str) -> ConnectFields {
    ConnectFields::new(BTreeMap::from([
        ("app_id".to_owned(), "cli_1".to_owned()),
        ("app_secret".to_owned(), secret.to_owned()),
    ]))
}

fn item(id: &str, at: i64, sender: &str, kind: &str, content: &Value) -> Value {
    json!({ "message_id": id, "msg_type": kind, "create_time": at.to_string(), "deleted": false, "chat_id": "oc_1",
        "sender": { "id": sender, "id_type": "open_id", "sender_type": if sender.starts_with("ou_") { "user" } else { "app" } },
        "body": { "content": content.to_string() },
        "mentions": [{ "key": "@_user_1", "id": "ou_2", "name": "Bob" }] })
}

#[tokio::test]
async fn an_app_is_connected_while_its_bot_is_on() {
    let (server, messenger, _) = lark().await;
    for (status, active) in [(2, true), (1, false)] {
        Mock::given(method("GET"))
            .and(path("/open-apis/bot/v3/info"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({ "code": 0, "msg": "ok",
                "bot": { "activate_status": status, "app_name": "Desk", "open_id": "ou_bot" } })),
            )
            .up_to_n_times(1)
            .mount(&server)
            .await;
        let bot = messenger.identify(&fields("secret")).await;
        assert_eq!(bot.is_ok_and(|bot| bot.id == "cli_1"), active);
    }
    Mock::given(method("POST"))
        .and(body_partial_json(json!({ "app_secret": "wrong" })))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({ "code": 10014, "msg": "invalid" })),
        )
        .mount(&server)
        .await;
    let refused = messenger.identify(&fields("wrong")).await.err().unwrap();
    assert_eq!(*refused.current_context(), BotError::Unauthorized);
    // An unknown refusal does not cost the owner a working secret.
    server.reset().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({ "code": 21_001, "msg": "" })),
        )
        .mount(&server)
        .await;
    let refused = messenger.identify(&fields("other")).await.err().unwrap();
    assert_eq!(*refused.current_context(), BotError::Unreachable);
}

#[tokio::test]
async fn added_groups_are_read_after_their_last_message() {
    let (server, messenger, bot) = lark().await;
    answer(
        "GET",
        "im/v1/chats",
        json!({ "has_more": false, "page_token": "", "items": [
        { "chat_id": "oc_1", "name": "Sales", "external": false, "chat_status": "normal" },
        { "chat_id": "oc_2", "name": "Partners", "external": true, "chat_status": "normal" } ] }),
    )
    .expect(1)
    .mount(&server)
    .await;
    answer(
        "GET",
        "im/v1/chats/oc_1/members",
        json!({ "has_more": false, "items": [{ "member_id": "ou_1", "name": "Ann" }] }),
    )
    .expect(1)
    .mount(&server)
    .await;
    let from_the_last = |request: &Request| {
        request
            .url
            .query()
            .is_some_and(|query| query.contains("container_id=oc_1&start_time=1700000000&"))
    };
    answer_when(from_the_last, "GET", "im/v1/messages", json!({ "has_more": false, "items": [
        { "message_id": "om_0", "msg_type": "system" },
        item("om_1", 1_700_000_000_100, "ou_1", "text", &json!({ "text": "Old" })),
        item("om_2", 1_700_000_000_200, "ou_1", "text", &json!({ "text": "Hi @_user_1" })),
        item("om_3", 1_700_000_000_300, "cli_1", "text", &json!({ "text": "Mine" })),
        item("om_4", 1_700_000_000_400, "ou_1", "file", &json!({ "file_key": "k", "file_name": "plan.pdf" })) ] }))
        .mount(&server)
        .await;
    answer_when(
        |request: &Request| {
            request
                .url
                .query()
                .is_some_and(|query| query.contains("container_id=oc_9&start_time=1699999995&"))
        },
        "GET",
        "im/v1/messages",
        json!({ "has_more": false, "items": [] }),
    )
    .mount(&server)
    .await;
    let since = at("1700000000000").unwrap();
    let added = ["oc_1", "oc_9"].map(|id| AddedChat {
        id: id.to_owned(),
        since,
    });
    let request = || PollRequest {
        cursor: Some(r#"{"read":{"oc_1":1700000000100},"next":"oc_9"}"#),
        added: &added,
        wait: Duration::from_secs(1),
    };
    let batch = messenger.poll(&bot, request()).await.unwrap();
    let [
        BotEvent::Chat { title, .. },
        BotEvent::Left { chat },
        BotEvent::Message(text),
        BotEvent::Message(file),
    ] = batch.events.as_slice()
    else {
        panic!("{:?}", batch.events);
    };
    assert_eq!((title.as_str(), chat.as_str()), ("Sales", "oc_9"));
    assert_eq!(text.text, "Hi @Bob");
    assert_eq!(text.sender.name.as_deref(), Some("Ann"));
    assert_eq!(file.files[0].locator, "file om_4 k");
    assert_eq!(file.files[0].mime, "application/pdf");
    let cursor: Cursor = serde_json::from_str(&batch.next_cursor.unwrap()).unwrap();
    assert_eq!(cursor.read["oc_1"], 1_700_000_000_400);
    assert_eq!(cursor.next, None);
    // The group added now is read from when it was added, not from this read.
    assert_eq!(cursor.read["oc_9"], 1_699_999_995_000);
    // The list is not read again.
    let again = messenger.poll(&bot, request()).await.unwrap();
    assert_eq!(again.events.len(), 2);
}

#[tokio::test]
async fn texts_answers_and_files_are_sent() {
    let (server, messenger, bot) = lark().await;
    let sent = |id: &str| json!({ "message_id": id, "create_time": "1700000000000" });
    answer_when(
        body_partial_json(
            json!({ "receive_id": "oc_1", "msg_type": "text", "content": r#"{"text":"Hi"}"# }),
        ),
        "POST",
        "im/v1/messages",
        sent("om_1"),
    )
    .mount(&server)
    .await;
    answer_when(
        body_partial_json(json!({ "msg_type": "image" })),
        "POST",
        "im/v1/messages/om_0/reply",
        sent("om_2"),
    )
    .mount(&server)
    .await;
    answer("POST", "im/v1/images", json!({ "image_key": "img" }))
        .mount(&server)
        .await;
    let text = messenger.send_text(&bot, "oc_1", "Hi", None).await.unwrap();
    let image = OutgoingFile {
        kind: MediaKind::Image,
        mime: "image/png".to_owned(),
        filename: "a.png".to_owned(),
        bytes: vec![1],
        caption: None,
    };
    let image = messenger
        .send_file(&bot, "oc_1", image, Some("om_0"))
        .await
        .unwrap();
    assert_eq!(
        (text.source_id.as_str(), image.source_id.as_str()),
        ("om_1", "om_2")
    );
}

#[tokio::test]
async fn an_expired_token_is_renewed_and_other_refusals_are_named() {
    let (server, messenger, bot) = lark().await;
    for (code, expected) in [
        (230_002, "chat_not_found"),
        (230_027, "bot_not_allowed"),
        (99_991_400, "rate_limited"),
        (99_991_663, "messenger_unavailable"),
    ] {
        Mock::given(method("DELETE"))
            .respond_with(
                ResponseTemplate::new(400).set_body_json(json!({ "code": code, "msg": "" })),
            )
            .up_to_n_times(1)
            .mount(&server)
            .await;
        let refused = messenger.delete_message(&bot, "oc_1", "om_1").await;
        assert_eq!(refused.unwrap_err().current_context().code(), expected);
    }
    server.reset().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "code": 0, "tenant_access_token": "t-1", "expire": 7200 })),
        )
        .expect(1)
        .mount(&server)
        .await;
    answer("DELETE", "im/v1/messages/om_1", json!({}))
        .mount(&server)
        .await;
    messenger
        .delete_message(&bot, "oc_1", "om_1")
        .await
        .unwrap();
}

#[tokio::test]
async fn a_file_is_downloaded_from_its_message() {
    let (server, messenger, bot) = lark().await;
    Mock::given(method("GET"))
        .and(path("/open-apis/im/v1/messages/om_4/resources/k"))
        .and(query_param("type", "file"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![7u8; 4]))
        .mount(&server)
        .await;
    let file = messenger.download(&bot, "file om_4 k", 4).await.unwrap();
    assert_eq!(file.len(), 4);
    // A refusal that passes is not the end of the file.
    for (code, passes) in [(99_991_400, true), (234_006, false), (99_991_663, true)] {
        Mock::given(method("GET"))
            .and(path("/open-apis/im/v1/messages/om_5/resources/k"))
            .respond_with(ResponseTemplate::new(400).set_body_json(json!({ "code": code })))
            .up_to_n_times(1)
            .mount(&server)
            .await;
        let error = messenger.download(&bot, "file om_5 k", 4).await;
        let error = error.err().unwrap();
        let rejected = matches!(error.current_context(), BotError::Rejected { .. });
        assert_eq!(rejected, !passes, "{code}");
    }
}

#[tokio::test]
async fn a_failure_after_the_first_group_keeps_what_was_read() {
    let (server, messenger, bot) = lark().await;
    answer(
        "GET",
        "im/v1/chats",
        json!({ "has_more": false, "items": [] }),
    )
    .mount(&server)
    .await;
    let of = |chat: &'static str| {
        move |request: &Request| {
            let query = request.url.query().unwrap_or_default();
            query.contains(&format!("container_id={chat}&"))
        }
    };
    let messages = json!({ "has_more": false, "items": [
        item("om_1", 1_700_000_000_100, "cli_2", "text", &json!({ "text": "Kept" })) ] });
    answer_when(of("oc_1"), "GET", "im/v1/messages", messages)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(of("oc_2"))
        .respond_with(
            ResponseTemplate::new(400).set_body_json(json!({ "code": wire::RATE_LIMITED })),
        )
        .mount(&server)
        .await;
    let since = at("1700000000000").unwrap();
    let added = ["oc_1", "oc_2"].map(|id| AddedChat {
        id: id.to_owned(),
        since,
    });
    let request = PollRequest {
        cursor: None,
        added: &added,
        wait: Duration::from_secs(1),
    };
    let batch = messenger.poll(&bot, request).await.unwrap();
    assert!(matches!(batch.events.last(), Some(BotEvent::Message(kept)) if kept.text == "Kept"));
    let cursor: Cursor = serde_json::from_str(&batch.next_cursor.unwrap()).unwrap();
    assert_eq!(cursor.next.as_deref(), Some("oc_2"));
}

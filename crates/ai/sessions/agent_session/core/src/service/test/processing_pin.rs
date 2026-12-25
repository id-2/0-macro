use super::*;
use crate::testing::RecordingRealtime;
use serde_json::json;

/// The frames of a client setting processing to `value`.
fn set_processing(id: i64, value: &str) -> [Message; 2] {
    let request = Message::ToRuntime(ToRuntimeMessage::Acp(AcpMessage(
        RawJsonRpcMessage::request(
            "session/set_config_option".into(),
            json!({"sessionId": "runtime-session", "configId": "processing", "value": value}),
            RequestId::Number(id),
        )
        .unwrap(),
    )));
    let reply = Message::ToServer(ToServerMessage::Acp(AcpMessage(
        RawJsonRpcMessage::response(
            RequestId::Number(id),
            Ok(json!({
                "configOptions": [{
                    "id": "processing", "name": "Processing", "type": "select",
                    "currentValue": value, "options": []
                }]
            })),
        ),
    )));
    [request, reply]
}

async fn append(
    logs: &mut impl AgentSessionLogWriter,
    session: AgentSessionId,
    frames: [Message; 2],
) {
    for content in frames {
        logs.append(AgentSessionLog {
            agent_session_id: session,
            user_id: None,
            content,
            logged_at: None,
        })
        .await
        .unwrap();
    }
}

#[tokio::test]
async fn the_session_row_follows_the_confirmed_setting() {
    let fx = fixture();
    let mut logs = connection(fx.repo.clone());

    append(&mut logs, fx.session, set_processing(1, "pinned")).await;
    assert!(fx.repo.processing_pinned(fx.session).await.unwrap());

    append(&mut logs, fx.session, set_processing(2, "helpers")).await;
    assert!(!fx.repo.processing_pinned(fx.session).await.unwrap());
}

/// A pin set before the row kept it is in the log alone.
#[tokio::test]
async fn a_pin_only_the_log_has_reaches_the_row_with_the_next_frame() {
    let fx = fixture();
    let mut logs = connection(fx.repo.clone());
    append(&mut logs, fx.session, set_processing(1, "pinned")).await;
    fx.repo
        .set_processing_pinned(fx.session, false)
        .await
        .unwrap();

    let mut reattached = connection(fx.repo.clone());
    let [request, _] = set_processing(2, "pinned");
    reattached
        .append(AgentSessionLog {
            agent_session_id: fx.session,
            user_id: None,
            content: request,
            logged_at: None,
        })
        .await
        .unwrap();

    assert!(fx.repo.processing_pinned(fx.session).await.unwrap());
}

/// A runtime may announce the change itself, in a notification that waits for
/// the next batch. A crash before that batch must not leave the row unpinned
/// and the log pinned.
#[tokio::test]
async fn an_announced_unpin_is_stored_before_the_row_follows_it() {
    let fx = fixture();
    let claim = claim_for_test(&fx.repo, fx.session).await;
    let mut logs = LiveSessionLogWriter::fenced(fx.repo.clone(), NoOpRealtime, claim);
    append(&mut logs, fx.session, set_processing(1, "pinned")).await;

    let appended = logs
        .append(AgentSessionLog {
            agent_session_id: fx.session,
            user_id: None,
            content: Message::ToServer(ToServerMessage::Acp(AcpMessage(
                RawJsonRpcMessage::notification(
                    "session/update".into(),
                    json!({
                        "sessionId": "runtime-session",
                        "update": {
                            "sessionUpdate": "config_option_update",
                            "configOptions": [{
                                "id": "processing", "name": "Processing", "type": "select",
                                "currentValue": "helpers", "options": []
                            }]
                        }
                    }),
                )
                .unwrap(),
            ))),
            logged_at: None,
        })
        .await
        .unwrap();

    assert!(!fx.repo.processing_pinned(fx.session).await.unwrap());
    let stored = AgentSessionLogRepo::list_by_session(&fx.repo, fx.session)
        .await
        .unwrap();
    assert!(stored.iter().any(|entry| entry.id == appended.log_id));
}

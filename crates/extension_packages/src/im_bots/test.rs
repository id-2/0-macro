use crate::im_bots::simulator::{
    BotPlatform, ImTransport, OpaqueSecretStore, SimulatedImTransport, TransportOutcome,
};
use crate::im_bots::{
    BotAccessRule, BotAgentRunner, BotRecord, FeishuEventV2, FeishuHeader, FeishuMessageBody,
    FeishuMessageEvent, FeishuSender, ImBotsService, ImBotsSettings, InboundEvent, IntakeResult,
    MessageDirection, QqEventData, QqGatewayEvent, ReceiptStatus,
};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct EchoAgent {
    turns: Mutex<Vec<(String, String, String)>>,
    cancelled: Mutex<Vec<String>>,
}

impl BotAgentRunner for EchoAgent {
    fn run_turn(&self, bot_id: &str, session_id: &str, text: &str) -> Result<String, String> {
        self.turns.lock().expect("turns").push((
            bot_id.to_owned(),
            session_id.to_owned(),
            text.to_owned(),
        ));
        Ok(format!("echo:{bot_id}:{text}"))
    }

    fn cancel_session(&self, session_id: &str) {
        self.cancelled
            .lock()
            .expect("cancelled")
            .push(session_id.to_owned());
    }
}

fn feishu_evt(
    bot_id: &str,
    event_id: &str,
    chat_id: &str,
    sender: &str,
    text: &str,
) -> InboundEvent {
    InboundEvent::from_feishu(
        bot_id,
        FeishuEventV2 {
            header: FeishuHeader {
                event_id: event_id.to_owned(),
                event_type: "im.message.receive_v1".to_owned(),
            },
            event: FeishuMessageEvent {
                sender: FeishuSender {
                    sender_id: sender.to_owned(),
                },
                message: FeishuMessageBody {
                    message_id: format!("m-{event_id}"),
                    chat_id: chat_id.to_owned(),
                    content: text.to_owned(),
                },
            },
        },
    )
    .expect("valid feishu event")
}

#[test]
fn acceptance_success_two_bots_identical_event_number_have_isolated_histories() {
    let secrets = Arc::new(OpaqueSecretStore::new());
    let transport = Arc::new(SimulatedImTransport::new(secrets.clone()));
    let agent = Arc::new(EchoAgent::default());
    let mut svc = ImBotsService::new(
        secrets.clone(),
        transport.clone(),
        agent.clone(),
        ImBotsSettings::default(),
    );

    let ref_a = secrets.put("A", "super-secret-token-A");
    let ref_b = secrets.put("B", "super-secret-token-B");

    svc.add_bot(BotRecord {
        bot_id: "A".to_owned(),
        label: "Bot A".to_owned(),
        platform: BotPlatform::SimulatorFeishu,
        app_id: "cli_a".to_owned(),
        secret_ref: ref_a,
        enabled: true,
        access: BotAccessRule::owner_only("owner-1"),
        agent_id: "agent-a".to_owned(),
    })
    .expect("add A");
    svc.add_bot(BotRecord {
        bot_id: "B".to_owned(),
        label: "Bot B".to_owned(),
        platform: BotPlatform::SimulatorFeishu,
        app_id: "cli_b".to_owned(),
        secret_ref: ref_b,
        enabled: true,
        access: BotAccessRule::owner_only("owner-1"),
        agent_id: "agent-b".to_owned(),
    })
    .expect("add B");

    // Both bots receive identical event number `evt-1` in chat `c-1`.
    let r_a = svc
        .intake_event(feishu_evt("A", "evt-1", "c-1", "owner-1", "hi"))
        .expect("deliver A");
    let r_b = svc
        .intake_event(feishu_evt("B", "evt-1", "c-1", "owner-1", "hi"))
        .expect("deliver B");

    let sid_a = svc.session_id_for("A", "c-1").expect("session A");
    let sid_b = svc.session_id_for("B", "c-1").expect("session B");
    assert_ne!(sid_a, sid_b);
    assert!(matches!(r_a, IntakeResult::Dispatched { .. }));
    assert!(matches!(r_b, IntakeResult::Dispatched { .. }));

    // Histories are strictly isolated.
    let hist_a = svc.history("A", "c-1");
    let hist_b = svc.history("B", "c-1");
    assert_eq!(hist_a.len(), 2);
    assert_eq!(hist_b.len(), 2);
    assert!(hist_a.iter().all(|m| m.bot_id == "A"));
    assert!(hist_b.iter().all(|m| m.bot_id == "B"));

    // Simulator recorded 1 send each: `echo:A:hi` and `echo:B:hi`.
    let sends_a = transport.sends_for_bot("A");
    let sends_b = transport.sends_for_bot("B");
    assert_eq!(sends_a.len(), 1);
    assert_eq!(sends_a[0].text, "echo:A:hi");
    assert_eq!(sends_b.len(), 1);
    assert_eq!(sends_b[0].text, "echo:B:hi");

    // Plaintext secrets never leak into persistent state or recorded sends.
    let dump = serde_json::to_string(&svc.snapshot_state()).expect("serialize");
    assert!(!dump.contains("super-secret-token-A"));
    assert!(!dump.contains("super-secret-token-B"));

    // QQ gateway payload also normalizes cleanly.
    let qq = InboundEvent::from_qq(
        "Q",
        QqGatewayEvent {
            op: 0,
            s: 42,
            t: "GROUP_AT_MESSAGE_CREATE".to_owned(),
            id: "qq-evt-1".to_owned(),
            d: QqEventData {
                id: "qq-msg-1".to_owned(),
                group_openid: Some("grp-1".to_owned()),
                author_openid: "u-1".to_owned(),
                content: "hello qq".to_owned(),
            },
        },
    )
    .expect("qq event");
    assert_eq!(qq.chat_id, "grp-1");
    assert_eq!(qq.event_id, "qq-evt-1");
}

#[test]
fn negative_duplicate_redelivery_across_restart_access_rule_and_uncertain_send() {
    let secrets = Arc::new(OpaqueSecretStore::new());
    let transport = Arc::new(SimulatedImTransport::new(secrets.clone()));
    let agent = Arc::new(EchoAgent::default());
    let mut svc = ImBotsService::new(
        secrets.clone(),
        transport.clone(),
        agent.clone(),
        ImBotsSettings::default(),
    );

    let ref_a = secrets.put("A", "tok-a");
    svc.add_bot(BotRecord {
        bot_id: "A".to_owned(),
        label: "Bot A".to_owned(),
        platform: BotPlatform::SimulatorFeishu,
        app_id: "cli_a".to_owned(),
        secret_ref: ref_a.clone(),
        enabled: true,
        access: BotAccessRule::owner_only("owner-1"),
        agent_id: "agent-a".to_owned(),
    })
    .expect("add A");

    // Live channels refused when `live_channels == false`.
    let live_err = svc
        .add_bot(BotRecord {
            bot_id: "LIVE".to_owned(),
            label: "Live".to_owned(),
            platform: BotPlatform::Feishu,
            app_id: "cli_live".to_owned(),
            secret_ref: secrets.put("LIVE", "tok-live"),
            enabled: true,
            access: BotAccessRule::owner_only("owner-1"),
            agent_id: "agent-live".to_owned(),
        })
        .unwrap_err();
    assert_eq!(live_err.code, "live_disabled");

    // First delivery succeeds.
    svc.intake_event(feishu_evt("A", "evt-1", "c-1", "owner-1", "hi"))
        .expect("first");
    // Two immediate redeliveries drop cleanly.
    for _ in 0..2 {
        let dup = svc
            .intake_event(feishu_evt("A", "evt-1", "c-1", "owner-1", "hi"))
            .expect("dup");
        assert!(matches!(dup, IntakeResult::DuplicateDropped { .. }));
    }

    // Simulated restart: third redelivery STILL drops cleanly!
    let snap = svc.snapshot_state();
    let mut restarted = ImBotsService::from_persistent_state(
        secrets.clone(),
        transport.clone(),
        agent.clone(),
        ImBotsSettings::default(),
        snap,
    );
    let after_restart = restarted
        .intake_event(feishu_evt("A", "evt-1", "c-1", "owner-1", "hi"))
        .expect("dup after restart");
    assert!(matches!(
        after_restart,
        IntakeResult::DuplicateDropped { .. }
    ));
    assert_eq!(agent.turns.lock().expect("turns").len(), 1);
    assert_eq!(transport.sends_for_bot("A").len(), 1);

    // Sender outside access.users is stored as Ignored and gets 0 turns.
    let ign = restarted
        .intake_event(feishu_evt("A", "evt-unauth", "c-1", "stranger", "ping"))
        .expect("ignored");
    assert!(matches!(ign, IntakeResult::IgnoredByAccessRule { .. }));
    assert_eq!(agent.turns.lock().expect("turns").len(), 1);
    assert!(
        restarted
            .history("A", "c-1")
            .iter()
            .any(|m| m.direction == MessageDirection::Ignored)
    );

    // Transport failure after dispatch records `Uncertain` and repeating operation_id does NOT retry.
    transport.inject_outcome("op-uncertain", TransportOutcome::Uncertain);
    let r1 = restarted
        .send_reply("A", "c-1", "op-uncertain", "maybe sent")
        .expect("uncertain receipt");
    assert_eq!(r1.status, ReceiptStatus::Uncertain);
    let sends_before = transport.sends_for_bot("A").len();
    let r2 = restarted
        .send_reply("A", "c-1", "op-uncertain", "maybe sent")
        .expect("idempotent return");
    assert_eq!(r2.status, ReceiptStatus::Uncertain);
    assert_eq!(transport.sends_for_bot("A").len(), sends_before);

    // Without send grant -> visible refusal and 0 sends.
    restarted.set_send_granted(false);
    let err = restarted
        .send_reply("A", "c-1", "op-denied", "blocked")
        .unwrap_err();
    assert_eq!(err.code, "permission_denied");
    assert_eq!(transport.sends_for_bot("A").len(), sends_before);
}

#[test]
fn cleanup_disable_removes_connections_and_remove_bot_deletes_secret_only_for_a() {
    let secrets = Arc::new(OpaqueSecretStore::new());
    let transport = Arc::new(SimulatedImTransport::new(secrets.clone()));
    let agent = Arc::new(EchoAgent::default());
    let mut svc = ImBotsService::new(
        secrets.clone(),
        transport.clone(),
        agent.clone(),
        ImBotsSettings::default(),
    );

    let ref_a = secrets.put("A", "tok-a");
    let ref_b = secrets.put("B", "tok-b");
    svc.add_bot(BotRecord {
        bot_id: "A".to_owned(),
        label: "A".to_owned(),
        platform: BotPlatform::SimulatorFeishu,
        app_id: "app-a".to_owned(),
        secret_ref: ref_a.clone(),
        enabled: true,
        access: BotAccessRule::owner_only("owner-1"),
        agent_id: "ag-a".to_owned(),
    })
    .unwrap();
    svc.add_bot(BotRecord {
        bot_id: "B".to_owned(),
        label: "B".to_owned(),
        platform: BotPlatform::SimulatorQq,
        app_id: "app-b".to_owned(),
        secret_ref: ref_b.clone(),
        enabled: true,
        access: BotAccessRule::owner_only("owner-1"),
        agent_id: "ag-b".to_owned(),
    })
    .unwrap();

    svc.intake_event(feishu_evt("A", "evt-1", "c-1", "owner-1", "hi"))
        .unwrap();
    svc.intake_event(feishu_evt("B", "evt-1", "c-1", "owner-1", "hi"))
        .unwrap();
    let sid_a = svc.session_id_for("A", "c-1").unwrap();
    svc.mark_turn_running(sid_a.clone());

    // Disable closes both connections, cancels running turn, refuses new events.
    svc.disable();
    assert!(transport.connected_bots().is_empty());
    assert!(agent.cancelled.lock().expect("c").contains(&sid_a));
    assert_eq!(
        svc.intake_event(feishu_evt("A", "evt-2", "c-1", "owner-1", "new"))
            .unwrap_err()
            .code,
        "deactivated"
    );

    // Re-enable reconnects both bots once, and redelivered `evt-1` is STILL dropped.
    svc.enable();
    assert_eq!(
        transport.connected_bots(),
        vec!["A".to_owned(), "B".to_owned()]
    );
    assert!(matches!(
        svc.intake_event(feishu_evt("A", "evt-1", "c-1", "owner-1", "hi"))
            .unwrap(),
        IntakeResult::DuplicateDropped { .. }
    ));

    // Removing bot A deletes A's secret; B's secret and history stay untouched.
    svc.remove_bot("A").unwrap();
    assert!(!secrets.has(&ref_a));
    assert!(secrets.has(&ref_b));
    assert_eq!(svc.history("B", "c-1").len(), 2);

    // delete-data wipes remaining state and B's secret.
    svc.delete_data();
    assert!(!secrets.has(&ref_b));
    assert!(svc.history("B", "c-1").is_empty());
}

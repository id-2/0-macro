use std::collections::BTreeMap;

use agent_client_protocol::RawJsonRpcMessage;
use agent_client_protocol::schema::v1::RequestId;
use serde_json::json;

use super::*;
use crate::domain::schema::executor::{
    AllowedCliTool, BrowserActionKind, BrowserRequest, CliArgValue, CliStream, DesktopCuaRequest,
    DesktopInputAction, ExecutorLeaseScope, FilesRequest, FilesResponse, InstanceProof,
    LeaseInventoryEntry, ProviderCliRequest, SshEnvRequest, TerminalRequest, TerminalSignalKind,
    WorktreeRequest,
};

#[test]
fn event_names_are_opaque_wire_strings() {
    let event_names = [
        SystemEvent::Unknown("runtime/ready".to_owned()),
        SystemEvent::Unknown("agent/started".to_owned()),
        SystemEvent::Unknown("vendor/custom-event".to_owned()),
    ];
    for name in event_names {
        let wire_name = name.as_str();
        assert_eq!(serde_json::to_value(&name).unwrap(), json!(wire_name));
        assert_eq!(
            serde_json::from_value::<SystemEvent>(json!(wire_name)).unwrap(),
            name
        );
    }
}

#[test]
fn acp_ready_round_trips_as_a_typed_variant() {
    assert_eq!(
        serde_json::to_value(SystemEvent::AcpReady).unwrap(),
        json!("acp_ready")
    );
    assert_eq!(
        serde_json::from_value::<SystemEvent>(json!("acp_ready")).unwrap(),
        SystemEvent::AcpReady
    );
}

#[test]
fn disconnected_round_trips_as_a_typed_variant() {
    assert_eq!(
        serde_json::to_value(SystemEvent::Disconnected).unwrap(),
        json!("disconnected")
    );
    assert_eq!(
        serde_json::from_value::<SystemEvent>(json!("disconnected")).unwrap(),
        SystemEvent::Disconnected
    );
}

#[test]
fn unknown_event_names_round_trip_losslessly() {
    let event = serde_json::from_value::<SystemEvent>(json!("vendor/custom-event")).unwrap();
    assert_eq!(
        event,
        SystemEvent::Unknown("vendor/custom-event".to_owned())
    );
    assert_eq!(
        serde_json::to_value(event).unwrap(),
        json!("vendor/custom-event")
    );
}

#[test]
fn to_server_message_event_has_the_specified_wire_shape() {
    let event = ToServerMessage::Event {
        event: SystemEvent::Unknown("agent/stopped".to_owned()),
    };

    assert_eq!(
        serde_json::to_value(event).unwrap(),
        json!({
            "type": "event",
            "event": "agent/stopped",
        })
    );
}

#[test]
fn acp_message_contains_an_acp_raw_jsonrpc_message() {
    let nested = RawJsonRpcMessage::request(
        "initialize".to_owned(),
        json!({ "protocolVersion": 1 }),
        RequestId::Number(1),
    )
    .unwrap();
    let delivery = ToRuntimeMessage::Acp(AcpMessage(nested));

    let message = serde_json::to_value(delivery).unwrap();
    assert_eq!(
        message,
        json!({
            "type": "acp",
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": 1,
            },
        })
    );

    let ToRuntimeMessage::Acp(AcpMessage(parsed)) =
        serde_json::from_value::<ToRuntimeMessage>(message).unwrap()
    else {
        panic!("expected ACP message")
    };
    assert_eq!(
        serde_json::to_value(parsed).unwrap(),
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": 1,
            },
        })
    );
}

#[test]
fn agents_changed_is_a_bare_hint() {
    assert_eq!(
        serde_json::to_value(ToRuntimeMessage::AgentsChanged).unwrap(),
        json!({ "type": "agentsChanged" })
    );
}

#[test]
fn model_probe_messages_carry_no_session_id_and_no_correlation() {
    let request = ToRuntimeMessage::ModelProbeRequest;
    let response = ToServerMessage::ModelProbeResponse {
        result: ModelProbeResult::Available {
            config_options: Vec::new(),
        },
    };

    assert_eq!(
        serde_json::to_value(request).unwrap(),
        json!({ "type": "modelProbeRequest" })
    );
    assert_eq!(
        serde_json::to_value(response).unwrap(),
        json!({
            "type": "modelProbeResponse",
            "result": {
                "status": "available",
                "configOptions": [],
            },
        })
    );
}

fn sample_channel() -> LeaseChannelAddress {
    LeaseChannelAddress::new(
        "01950000-0000-7000-8000-000000000001",
        3,
        "00000000-0000-0000-0000-0000004a125a",
        "01950000-0000-7000-8000-000000000099",
    )
}

#[test]
fn p22_executor_request_variants_round_trip_losslessly() {
    let channel = sample_channel();
    let mut cli_args = BTreeMap::new();
    cli_args.insert(
        "prompt".to_owned(),
        CliArgValue::String("status".to_owned()),
    );

    let requests = vec![
        ExecutorRequestPayload::LeaseOpen {
            profile_id: "prof-1".to_owned(),
            install_id: "inst-1".to_owned(),
            authority_epoch: 1,
            resource_kind: "fs-root".to_owned(),
            resource_key: "/workspace".to_owned(),
            exclusive: false,
            ttl_seconds: 300,
            scope: ExecutorLeaseScope::PathPrefix {
                prefix: "/workspace".to_owned(),
            },
        },
        ExecutorRequestPayload::LeaseStop {
            reason: "revoked".to_owned(),
        },
        ExecutorRequestPayload::LeaseInventoryRequest,
        ExecutorRequestPayload::Files(FilesRequest::Write {
            path: "README.md".to_owned(),
            chunk_base64: "aGVsbG8=".to_owned(),
            seq: 0,
            last: true,
            if_revision: Some("1700000000-5".to_owned()),
        }),
        ExecutorRequestPayload::Terminal(TerminalRequest::Signal {
            profile_id: "prof-1".to_owned(),
            signal: TerminalSignalKind::Interrupt,
        }),
        ExecutorRequestPayload::Worktree(WorktreeRequest::Create {
            repo_root: "/workspace/repo".to_owned(),
            name: "feat-alpha".to_owned(),
            base_ref: "main".to_owned(),
        }),
        ExecutorRequestPayload::ProviderCli(ProviderCliRequest::Run {
            tool: AllowedCliTool::Codex,
            operation: "exec".to_owned(),
            args: cli_args,
            cwd: "/workspace/repo".to_owned(),
            timeout_ms: 60_000,
            stdin_base64: None,
        }),
        ExecutorRequestPayload::Browser(BrowserRequest::Action {
            action: BrowserActionKind::Click { x: 42, y: 84 },
        }),
        ExecutorRequestPayload::SshEnv(SshEnvRequest::Exec {
            host_alias: "build-box".to_owned(),
            remote_cwd: "/srv/app".to_owned(),
            argv: vec!["uname".to_owned(), "-a".to_owned()],
            timeout_ms: 15_000,
        }),
        ExecutorRequestPayload::DesktopCua(DesktopCuaRequest::InputAction {
            window_id: "win-12".to_owned(),
            action: DesktopInputAction::KeyChord {
                chord: "Enter".to_owned(),
            },
        }),
    ];

    for (idx, payload) in requests.into_iter().enumerate() {
        let envelope = ToRuntimeMessage::ExecutorRequest(Box::new(ExecutorRequest {
            request_id: format!("req-{idx}"),
            channel: channel.clone(),
            payload: payload.clone(),
        }));
        let encoded = serde_json::to_value(&envelope).unwrap();
        assert_eq!(encoded["type"], json!("executorRequest"));
        assert_eq!(encoded["channel"]["leaseId"], json!(channel.lease_id));
        assert_eq!(encoded["channel"]["generation"], json!(3));
        assert_eq!(encoded["channel"]["harnessId"], json!(channel.harness_id));
        assert_eq!(
            encoded["channel"]["runtimeConnectionId"],
            json!(channel.runtime_connection_id)
        );
        let decoded: ToRuntimeMessage = serde_json::from_value(encoded).unwrap();
        match decoded {
            ToRuntimeMessage::ExecutorRequest(req) => {
                assert_eq!(req.request_id, format!("req-{idx}"));
                assert_eq!(req.channel, channel);
                assert_eq!(req.payload, payload);
            }
            other => panic!("unexpected variant: {other:?}"),
        }
    }
}

#[test]
fn p22_executor_response_and_event_round_trip_losslessly() {
    let channel = sample_channel();

    let responses = vec![
        ExecutorResponsePayload::LeaseOpened {
            boot_id: "boot-1".to_owned(),
            instance: InstanceProof::Endpoint {
                host: "127.0.0.1".to_owned(),
                port: 8443,
                instance_key_sha256: "a".repeat(64),
                tls_fingerprint_sha256: Some("b".repeat(64)),
            },
            local_expires_at_ms: 1_700_000_900_000,
        },
        ExecutorResponsePayload::LeaseInventory {
            boot_id: "boot-1".to_owned(),
            leases: vec![LeaseInventoryEntry {
                lease_id: channel.lease_id.clone(),
                generation: channel.generation,
                install_id: "inst-1".to_owned(),
                profile_id: "prof-1".to_owned(),
                resource_kind: "fs-root".to_owned(),
                resource_key: "/workspace".to_owned(),
                instance: InstanceProof::Directory {
                    device: 7,
                    inode: 99,
                },
                local_expires_at_ms: 1_700_000_900_000,
            }],
        },
        ExecutorResponsePayload::Rejected {
            code: ExecutorErrorCode::LeaseStale,
            detail: "stopped".to_owned(),
        },
        ExecutorResponsePayload::Files(FilesResponse::Written {
            revision: "1700000001-12".to_owned(),
        }),
    ];

    for (idx, payload) in responses.into_iter().enumerate() {
        let msg: FromRuntimeMessage =
            ToServerMessage::ExecutorResponse(Box::new(ExecutorResponse {
                request_id: format!("resp-{idx}"),
                channel: channel.clone(),
                payload: payload.clone(),
            }));
        let encoded = serde_json::to_value(&msg).unwrap();
        assert_eq!(encoded["type"], json!("executorResponse"));
        let decoded: FromRuntimeMessage = serde_json::from_value(encoded).unwrap();
        match decoded {
            ToServerMessage::ExecutorResponse(resp) => {
                assert_eq!(resp.payload, payload);
                assert_eq!(resp.channel, channel);
            }
            other => panic!("unexpected variant: {other:?}"),
        }
    }

    let event = ToServerMessage::ExecutorEvent(Box::new(ExecutorEvent {
        channel: channel.clone(),
        seq: 7,
        payload: ExecutorEventPayload::CliOutput {
            stream: CliStream::Stderr,
            data_base64: "ZXJy".to_owned(),
        },
    }));
    let encoded = serde_json::to_value(&event).unwrap();
    assert_eq!(encoded["type"], json!("executorEvent"));
    let decoded: ToServerMessage = serde_json::from_value(encoded).unwrap();
    match decoded {
        ToServerMessage::ExecutorEvent(evt) => {
            assert_eq!(evt.seq, 7);
            assert_eq!(evt.channel, channel);
        }
        other => panic!("unexpected variant: {other:?}"),
    }
}

#[test]
fn p22_accepts_header_negotiation_requires_leases_token() {
    // Domain tag without `leases` must never enable any capability (Contract §17.1).
    let without_leases = ExecutorCapabilities::from_header_tokens(["files", "terminal", "browser"]);
    assert!(!without_leases.leases);
    assert!(!without_leases.supports(ExecutorCapability::Files));
    assert!(!without_leases.supports(ExecutorCapability::Terminal));
    assert!(!without_leases.supports(ExecutorCapability::Browser));

    // Full header enables all 7 capabilities plus legacy `fs` alias.
    let full = ExecutorCapabilities::from_header_tokens([
        "agents-changed",
        "leases",
        "files",
        "terminal",
        "worktree",
        "provider-cli",
        "browser",
        "ssh-env",
        "desktop-cua",
    ]);
    for cap in ExecutorCapability::ALL {
        assert!(full.supports(cap), "expected {cap:?} to be supported");
    }

    let fs_alias = ExecutorCapabilities::from_header_tokens(["leases", "fs"]);
    assert!(fs_alias.supports(ExecutorCapability::Files));
    assert!(!fs_alias.supports(ExecutorCapability::Terminal));

    let header = ExecutorCapabilities::all().to_header_value(&[ACCEPTS_AGENTS_CHANGED]);
    assert_eq!(
        header,
        "agents-changed,leases,files,terminal,worktree,provider-cli,browser,ssh-env,desktop-cua"
    );
}

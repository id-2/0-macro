//! Wire and capability-negotiation conformance assertions (Contract P22).

use agent_runtime_protocol_core::schema::executor::{
    ExecutorCapabilities, ExecutorCapability, ExecutorErrorCode, ExecutorRequest,
    ExecutorRequestPayload, ExecutorResponse, ExecutorResponsePayload, FilesRequest,
    LeaseChannelAddress, MAX_EXECUTOR_MESSAGE_BYTES,
};
use agent_runtime_protocol_core::schema::v0::{ToRuntimeMessage, ToServerMessage};

/// Verify that a request may be sent to a runtime with `negotiated` capabilities
/// and fits within [`MAX_EXECUTOR_MESSAGE_BYTES`].
///
/// Returns `Ok(encoded_json)` when admissible, or an [`ExecutorErrorCode`]
/// (`ExecutorUnavailable` when the runtime did not advertise the capability
/// alongside `"leases"`, or `InvalidInput` when the wire payload exceeds 1 MiB).
pub fn guard_outbound_executor_request(
    negotiated: &ExecutorCapabilities,
    request: &ExecutorRequest,
) -> Result<String, ExecutorErrorCode> {
    if !negotiated.supports_payload(&request.payload) {
        return Err(ExecutorErrorCode::ExecutorUnavailable);
    }
    let encoded = serde_json::to_string(&ToRuntimeMessage::ExecutorRequest(Box::new(
        request.clone(),
    )))
    .map_err(|_| ExecutorErrorCode::InvalidInput)?;
    if encoded.len() > MAX_EXECUTOR_MESSAGE_BYTES {
        return Err(ExecutorErrorCode::InvalidInput);
    }
    Ok(encoded)
}

/// Assert P22 conformance for a pair of `(ToRuntimeMessage, ToServerMessage)`.
pub fn assert_wire_roundtrip(request: &ExecutorRequest, response: &ExecutorResponse) {
    let req_wire = serde_json::to_string(&ToRuntimeMessage::ExecutorRequest(Box::new(
        request.clone(),
    )))
    .expect("executor request must serialize");
    assert!(
        req_wire.len() <= MAX_EXECUTOR_MESSAGE_BYTES,
        "serialized request exceeded 1 MiB"
    );
    let req_back: ToRuntimeMessage =
        serde_json::from_str(&req_wire).expect("executor request must deserialize");
    match req_back {
        ToRuntimeMessage::ExecutorRequest(decoded) => assert_eq!(decoded.as_ref(), request),
        other => panic!("expected ExecutorRequest, got {other:?}"),
    }

    let resp_wire = serde_json::to_string(&ToServerMessage::ExecutorResponse(Box::new(
        response.clone(),
    )))
    .expect("executor response must serialize");
    assert!(
        resp_wire.len() <= MAX_EXECUTOR_MESSAGE_BYTES,
        "serialized response exceeded 1 MiB"
    );
    let resp_back: ToServerMessage =
        serde_json::from_str(&resp_wire).expect("executor response must deserialize");
    match resp_back {
        ToServerMessage::ExecutorResponse(decoded) => assert_eq!(decoded.as_ref(), response),
        other => panic!("expected ExecutorResponse, got {other:?}"),
    }
}

/// Assert that a runtime lacking a capability token never receives requests for it.
pub fn assert_capability_gate_enforced(channel: LeaseChannelAddress) {
    let legacy_runtime = ExecutorCapabilities::default();
    let files_req = ExecutorRequest {
        request_id: "req-p22-gate".to_owned(),
        channel: channel.clone(),
        payload: ExecutorRequestPayload::Files(FilesRequest::Stat {
            path: "README.md".to_owned(),
        }),
    };
    assert_eq!(
        guard_outbound_executor_request(&legacy_runtime, &files_req),
        Err(ExecutorErrorCode::ExecutorUnavailable)
    );

    let mut only_files = ExecutorCapabilities {
        leases: true,
        ..Default::default()
    };
    only_files.set(ExecutorCapability::Files, true);
    assert!(guard_outbound_executor_request(&only_files, &files_req).is_ok());

    let response = ExecutorResponse {
        request_id: files_req.request_id.clone(),
        channel,
        payload: ExecutorResponsePayload::Rejected {
            code: ExecutorErrorCode::ExecutorUnavailable,
            detail: "capability not advertised".to_owned(),
        },
    };
    assert_wire_roundtrip(&files_req, &response);
}

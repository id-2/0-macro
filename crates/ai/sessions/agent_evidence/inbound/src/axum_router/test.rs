use super::*;

#[test]
fn refusals_answer_with_their_own_status() {
    let status = |error: AgentEvidenceApiError| error.into_response().status();
    assert_eq!(
        status(AgentEvidenceApiError::NotInPerson),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        status(EvidenceError::Forbidden.into()),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        status(EvidenceError::ResultMoved.into()),
        StatusCode::CONFLICT
    );
    assert_eq!(status(EvidenceError::Tampered.into()), StatusCode::CONFLICT);
}

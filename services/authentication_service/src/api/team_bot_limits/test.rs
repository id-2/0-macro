use super::*;

/// The app tells a member and a mistyped amount apart by these.
#[test]
fn each_refusal_has_its_status_and_code() {
    for (error, status, code, allowed) in [
        (
            TeamLimitError::NotAdmin,
            StatusCode::FORBIDDEN,
            TeamBotLimitErrorCode::NotTeamAdmin,
            None,
        ),
        (
            TeamLimitError::NotMember,
            StatusCode::NOT_FOUND,
            TeamBotLimitErrorCode::NotInTeam,
            None,
        ),
        (
            TeamLimitError::OutOfRange {
                allowed_micros: 50_000_000,
            },
            StatusCode::BAD_REQUEST,
            TeamBotLimitErrorCode::LimitOutOfRange,
            Some(50_000_000),
        ),
        (
            TeamLimitError::Store(sqlx::Error::PoolClosed),
            StatusCode::INTERNAL_SERVER_ERROR,
            TeamBotLimitErrorCode::Unavailable,
            None,
        ),
    ] {
        let Refusal(answered, body) = error.into();
        assert_eq!(
            (answered, body.code, body.allowed_micros),
            (status, code, allowed)
        );
    }
}

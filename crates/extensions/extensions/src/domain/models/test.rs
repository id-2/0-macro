use chrono::{TimeZone, Utc};

use super::*;

#[test]
fn package_ids() {
    assert!(PackageId::parse("rox.team-tasks").is_ok());
    assert!(PackageId::parse("acme.tools.v2").is_ok());
    for bad in [
        "rox",
        "Rox.tasks",
        "rox.",
        ".tasks",
        "rox..tasks",
        "rox.tasks_x",
        "-rox.tasks",
    ] {
        assert_eq!(PackageId::parse(bad), Err(ErrorCode::InvalidInput), "{bad}");
    }
    assert!(PackageId::parse(&format!("rox.{}", "a".repeat(130))).is_err());
}

#[test]
fn part_ids() {
    assert!(PartId::parse("board").is_ok());
    for bad in ["b", "Board", "board-", "1board", "bo_ard"] {
        assert!(PartId::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn closed_enums_round_trip() {
    for code in ErrorCode::ALL {
        assert_eq!(ErrorCode::parse(code.as_str()), Some(*code));
        assert_eq!(
            serde_json::to_value(code).unwrap(),
            serde_json::json!(code.as_str())
        );
    }
    assert_eq!(ErrorCode::ALL.len(), 67, "contract 6.6 lists 67 codes");
    for phase in OperationPhase::ALL {
        assert_eq!(OperationPhase::parse(phase.as_str()), Some(*phase));
    }
    assert!(ErrorCode::parse("nope").is_none());
}

fn plan(revision: u64) -> Plan {
    let id = OperationId(Uuid::from_u128(1));
    Plan::new(
        id,
        ProfileId(Uuid::from_u128(2)),
        revision,
        7,
        vec![Change {
            kind: ChangeKind::Install,
            package_id: PackageId::parse("rox.team-tasks").unwrap(),
            version: None,
            parts: None,
            capabilities: None,
            settings: None,
            ttl: None,
            bot: None,
        }],
        PlanEffect {
            profile_kind: ProfileKind::Personal,
            steps: Vec::new(),
            permission_diff: Vec::new(),
            blocked_by: Vec::new(),
            bot: None,
        },
        ConsentNeed::NotRequired,
        Utc.with_ymd_and_hms(2026, 12, 11, 9, 10, 0).unwrap(),
    )
}

#[test]
fn digest_is_stable_and_covers_the_revision() {
    let first = plan(3);
    assert_eq!(first.digest, plan(3).digest);
    assert_eq!(first.digest, first.recompute_digest());
    assert_eq!(first.digest.as_str().len(), 64);
    assert_ne!(first.digest, plan(4).digest);
    // A stored plan read back from JSON keeps its digest.
    let stored: Plan = serde_json::from_value(serde_json::to_value(&first).unwrap()).unwrap();
    assert_eq!(stored.recompute_digest(), first.digest);
}

#[test]
fn user_id_debug_hides_the_email() {
    assert_eq!(
        format!("{:?}", UserId::new("macro|alice@example.com")),
        "UserId(..)"
    );
}

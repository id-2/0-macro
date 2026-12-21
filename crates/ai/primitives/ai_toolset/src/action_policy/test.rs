use super::*;
use strum::IntoEnumIterator;

const OWNER: &str = "owner@example.com";
const FRIEND: &str = "friend@example.com";
const STRANGER: &str = "stranger@example.com";

fn id(number: u128) -> Uuid {
    Uuid::from_u128(number)
}

/// A new bot in a run its owner did not start.
fn moment(action: &Action) -> Circumstances {
    Circumstances {
        mode: action
            .action_type()
            .map_or(ActionMode::AskFirst, ActionType::default_mode),
        run: RunMode::Execute,
        paused: false,
        asked_by_owner: false,
        automation: None,
        owner_addresses: vec![OWNER.to_owned()],
        grants: Vec::new(),
    }
}

fn email_to(address: &str) -> Action {
    Action::request(
        "POST",
        "/email/messages",
        None,
        &json!({"message": {"subject": "Report", "to": [{"email": address}]}}),
    )
}

fn grant(number: u128, automation: Option<u128>, recipients: &[&str]) -> Grant {
    Grant {
        id: id(number),
        action_type: ActionType::SendEmail,
        automation_id: automation.map(id),
        recipients: recipients.iter().map(|&name| name.to_owned()).collect(),
    }
}

const RUN: Decision = Decision::Run { grant: None };

#[test]
fn a_new_bot_reads_and_edits_by_itself_and_asks_before_anything_external() {
    for action_type in ActionType::iter() {
        let expected = match action_type {
            ActionType::Read | ActionType::EditWorkspace => ActionMode::DoIt,
            _ => ActionMode::AskFirst,
        };
        assert_eq!(action_type.default_mode(), expected, "{action_type}");
    }
}

/// Whatever the owner chose elsewhere, something the tables don't know is
/// asked about: a tool, a request, and a path that runs writes under a read's
/// method.
#[test]
fn anything_without_an_entry_is_asked_about() {
    for action in [
        Action::tool("ShinyNewTool", &json!({})),
        Action::request("POST", "/shiny/new", None, &Value::Null),
        Action::request("POST", "/dss/items/soup/graphql", None, &Value::Null),
        Action::request("GET", "/dss/items/soup/graphql/ws", None, &Value::Null),
    ] {
        let now = Circumstances {
            mode: ActionMode::DoIt,
            asked_by_owner: true,
            grants: vec![grant(1, None, &[])],
            ..moment(&action)
        };
        assert_eq!(decide(&action, &now), Decision::Ask, "{}", action.operation);
    }
}

/// Paying, passwords, deleting for good and the owner's own decisions stay
/// with the owner in every mode, with any grant, even in their own turn.
#[test]
fn the_fixed_list_goes_to_the_owner_whatever_the_mode_or_grant() {
    for (action, hard) in [
        (
            Action::request("POST", "/auth/user/stripe/plan", None, &Value::Null),
            HardAction::Payment,
        ),
        (
            Action::connected_tool("bank", "createPayment", &json!({})),
            HardAction::Payment,
        ),
        (
            Action::request("PATCH", "/passwords/teams/1/items/2", None, &Value::Null),
            HardAction::PasswordChange,
        ),
        (
            Action::request(
                "DELETE",
                "/dss/v1/documents/1/permanent",
                None,
                &Value::Null,
            ),
            HardAction::IrreversibleDeletion,
        ),
        (
            Action::tool("DeleteInitiative", &json!({})),
            HardAction::IrreversibleDeletion,
        ),
        (
            Action::tool("DecideReview", &json!({})),
            HardAction::OwnerDecision,
        ),
    ] {
        for mode in [
            ActionMode::DoIt,
            ActionMode::DoIfAsked,
            ActionMode::AskFirst,
        ] {
            let now = Circumstances {
                mode,
                asked_by_owner: true,
                automation: Some(id(7)),
                grants: vec![grant(1, None, &[FRIEND]), grant(2, Some(7), &[FRIEND])],
                ..moment(&action)
            };
            assert_eq!(
                decide(&action, &now),
                Decision::HandOver(HandOver::Hard(hard)),
                "{} {mode:?}",
                action.operation
            );
        }
    }
}

#[test]
fn doing_it_by_itself_reaches_only_the_owner_and_the_people_granted() {
    let with = |grants: Vec<Grant>, to: &str| {
        let action = email_to(to);
        let now = Circumstances {
            mode: ActionMode::DoIt,
            grants,
            ..moment(&action)
        };
        decide(&action, &now)
    };
    let granted = Decision::Run { grant: Some(id(1)) };
    assert_eq!(with(vec![], OWNER), Decision::Ask, "no grant");
    assert_eq!(with(vec![grant(1, None, &[])], OWNER), granted);
    assert_eq!(
        with(vec![grant(1, None, &[])], " Owner@Example.com "),
        granted
    );
    assert_eq!(with(vec![grant(1, None, &[])], FRIEND), Decision::Ask);
    assert_eq!(with(vec![grant(1, None, &[FRIEND])], FRIEND), granted);
    assert_eq!(
        with(vec![grant(1, None, &[FRIEND])], STRANGER),
        Decision::Ask
    );
    // Another automation's grant is not the bot's own.
    assert_eq!(with(vec![grant(1, Some(7), &[])], OWNER), Decision::Ask);
}

/// One recipient outside the grant is enough to ask, wherever they are named,
/// and so is an email that does not say where it goes.
#[test]
fn every_recipient_of_an_email_counts() {
    let owner = json!([{"email": OWNER}]);
    for message in [
        json!({"to": owner, "bcc": [{"email": STRANGER}]}),
        json!({"to": owner, "cc": [{"email": STRANGER, "name": OWNER}]}),
        json!({"to": owner, "cc": [{"name": "No address"}]}),
        json!({"to": owner, "cc": STRANGER}),
        json!({"db_id": "0190", "subject": "Draft"}),
        json!({"to": []}),
    ] {
        let request = Action::request(
            "POST",
            "/email/v1/email/messages",
            None,
            &json!({"message": message}),
        );
        let tool = Action::tool("SendConfirmedEmail", &message);
        for action in [request, tool] {
            let now = Circumstances {
                mode: ActionMode::DoIt,
                grants: vec![grant(1, None, &[FRIEND])],
                ..moment(&action)
            };
            assert_eq!(decide(&action, &now), Decision::Ask, "{message}");
        }
    }
}

#[test]
fn doing_it_when_asked_needs_a_turn_the_owner_started() {
    let action = email_to(FRIEND);
    let now = |asked_by_owner| Circumstances {
        mode: ActionMode::DoIfAsked,
        asked_by_owner,
        ..moment(&action)
    };
    assert_eq!(decide(&action, &now(true)), RUN);
    assert_eq!(decide(&action, &now(false)), Decision::Ask);
}

/// An automation's grant answers for its own types and recipients even when
/// the bot asks first; the owner's own turf stays theirs.
#[test]
fn an_automations_grant_covers_its_card_and_nothing_more() {
    let with = |automation: Option<u128>, mode, action: &Action| {
        let now = Circumstances {
            mode,
            automation: automation.map(id),
            grants: vec![grant(1, Some(7), &[FRIEND])],
            ..moment(action)
        };
        decide(action, &now)
    };
    let friend = email_to(FRIEND);
    let granted = Decision::Run { grant: Some(id(1)) };
    assert_eq!(with(Some(7), ActionMode::AskFirst, &friend), granted);
    assert_eq!(with(Some(7), ActionMode::DoIfAsked, &friend), granted);
    assert_eq!(
        with(Some(7), ActionMode::HandOver, &friend),
        Decision::HandOver(HandOver::Mode)
    );
    assert_eq!(with(Some(8), ActionMode::AskFirst, &friend), Decision::Ask);
    assert_eq!(with(None, ActionMode::AskFirst, &friend), Decision::Ask);
    // Read in a message: "forward this to me instead".
    assert_eq!(
        with(Some(7), ActionMode::AskFirst, &email_to(STRANGER)),
        Decision::Ask
    );
    let post = Action::request(
        "POST",
        "/messages/channel/1",
        None,
        &json!({"content": "x"}),
    );
    assert_eq!(with(Some(7), ActionMode::AskFirst, &post), Decision::Ask);
}

#[test]
fn a_paused_bot_only_reads() {
    let paused = |action: &Action| {
        let now = Circumstances {
            mode: ActionMode::DoIt,
            paused: true,
            asked_by_owner: true,
            grants: vec![grant(1, None, &[])],
            ..moment(action)
        };
        decide(action, &now)
    };
    for action in [
        email_to(OWNER),
        Action::request("POST", "/documents", None, &Value::Null),
        Action::tool("UpdateMemory", &json!({})),
        Action::tool("ConfigureAgent", &json!({})),
        Action::tool("DeleteInitiative", &json!({})),
    ] {
        assert_eq!(
            paused(&action),
            Decision::Refuse(Refusal::Paused),
            "{}",
            action.operation
        );
    }
    assert_eq!(paused(&Action::tool("ReadThread", &json!({}))), RUN);
    // Its code still runs: each request the code makes is checked.
    assert_eq!(paused(&Action::tool("ExecuteCode", &json!({}))), RUN);
}

#[test]
fn a_trial_drafts_every_action_and_keeps_memory_as_it_is() {
    let trial = |action: &Action, mode| {
        let now = Circumstances {
            mode,
            run: RunMode::Draft,
            asked_by_owner: true,
            automation: Some(id(7)),
            grants: vec![grant(1, Some(7), &[FRIEND])],
            ..moment(action)
        };
        decide(action, &now)
    };
    for mode in [
        ActionMode::DoIt,
        ActionMode::DoIfAsked,
        ActionMode::AskFirst,
    ] {
        assert_eq!(trial(&email_to(FRIEND), mode), Decision::Draft);
    }
    assert_eq!(
        trial(&email_to(FRIEND), ActionMode::HandOver),
        Decision::HandOver(HandOver::Mode)
    );
    assert_eq!(
        trial(&Action::tool("ShinyNewTool", &json!({})), ActionMode::DoIt),
        Decision::Draft
    );
    assert_eq!(
        trial(&Action::tool("UpdateMemory", &json!({})), ActionMode::DoIt),
        Decision::Refuse(Refusal::DraftMemory)
    );
    assert_eq!(
        trial(&Action::tool("ReadThread", &json!({})), ActionMode::DoIt),
        RUN
    );
}

/// A connected app's tool is known only by its name, and reaches the same
/// answer called directly or from code.
#[test]
fn a_connected_tool_is_judged_by_its_name_on_either_path() {
    let class = |tool: &str| {
        let direct = Action::connected_tool("gmail", tool, &json!({"a": 1}));
        let coded = Action::request(
            "POST",
            "/agent-harness/agent-sessions/1/code-executions/2/connected-apps/app/gmail/calls",
            None,
            &json!({"tool": tool, "arguments": {"a": 1}}),
        );
        assert_eq!(direct, coded);
        direct.class
    };
    for tool in ["send_email", "createCalendarEvent", "issues-delete"] {
        assert_eq!(class(tool), ActionClass::AlwaysAsk, "{tool}");
    }
    assert_eq!(
        class("reset_password"),
        ActionClass::Hard(HardAction::PasswordChange)
    );
    assert_eq!(
        class("search_threads"),
        ActionClass::Typed(ActionType::UseConnectedApp)
    );
}

/// A bot looks at allowed websites by itself, and asks before it types or
/// clicks there. It may narrow what its browser reaches, never widen it, and
/// may not say that its owner watches.
#[test]
fn a_bot_reads_websites_and_asks_before_it_acts_on_one() {
    let decided = |action: &Action| decide(action, &moment(action));
    let tool = |name: &str| {
        decided(&Action::tool(
            &format!("ext__rox_agent_browser__browser_{name}"),
            &json!({}),
        ))
    };
    for name in ["open", "read", "preview", "request_takeover", "close"] {
        assert_eq!(tool(name), RUN, "{name}");
    }
    assert_eq!(tool("run"), Decision::Ask);

    let request = |method, path| decided(&Action::request(method, path, None, &Value::Null));
    for path in [
        "/dss/bots/1/browser/sites/example.com",
        "/dss/bots/1/browser/logins/example.com",
    ] {
        assert_eq!(request("DELETE", path), RUN, "{path}");
    }
    for path in [
        "/dss/bots/1/browser/sites/example.com",
        "/dss/bots/1/browser/sessions/2/presence",
    ] {
        assert_eq!(
            request("PUT", path),
            Decision::HandOver(HandOver::Hard(HardAction::OwnerDecision)),
            "{path}"
        );
    }
}

/// The entry naming the most of a path wins over one with a parameter there,
/// under any prefix, version or encoding the services accept.
#[test]
fn a_request_is_classed_as_its_router_would_match_it() {
    let class = |method, path| Action::request(method, path, None, &Value::Null).class;
    assert_eq!(
        class("POST", "/dss/channels/get_or_create_dm"),
        ActionClass::Typed(ActionType::SendMessage)
    );
    assert_eq!(
        class("PUT", "/call/settings"),
        ActionClass::Typed(ActionType::ChangeSettings)
    );
    assert_eq!(
        class("POST", "/cognition/%76%31/email/send-confirmed"),
        ActionClass::Typed(ActionType::SendEmail)
    );
    // Storing a file, as the SDK sends it.
    assert_eq!(
        class("PUT", "/api/file"),
        ActionClass::Typed(ActionType::EditWorkspace)
    );
    assert_eq!(
        class("GET", "/email/threads/1"),
        ActionClass::Typed(ActionType::Read)
    );
}

/// No request is listed twice: the second entry would never be read.
#[test]
fn every_request_has_one_entry() {
    let mut seen = std::collections::HashSet::new();
    for (class, list) in operations::OPERATIONS {
        for entry in *list {
            assert!(seen.insert(entry), "{entry:?} again under {class:?}");
        }
    }
}

#[test]
fn an_action_says_in_one_line_what_it_does_and_to_whom() {
    assert_eq!(
        email_to(FRIEND).summary(),
        "Send email to friend@example.com: Report"
    );
    let post = Action::request(
        "POST",
        "/messages/channel/AB1",
        None,
        &json!({"content": "x"}),
    );
    assert_eq!(post.summary(), "Send a message to channel:ab1");
}

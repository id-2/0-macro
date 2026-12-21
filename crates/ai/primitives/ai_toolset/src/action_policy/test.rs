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
        sub_routine: None,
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

/// What a person brings in from another AI is asked about in every mode, its
/// progress is read freely, and what only a person's session may do is theirs.
#[test]
fn bringing_in_work_from_another_ai_is_never_done_unasked() {
    let decided = |method, path| {
        let action = Action::request(method, path, None, &Value::Null);
        let now = Circumstances {
            mode: ActionMode::DoIt,
            asked_by_owner: true,
            grants: vec![grant(1, None, &[])],
            ..moment(&action)
        };
        decide(&action, &now)
    };
    for path in [
        "/agent-harness/agent-sessions/import",
        "/cognition/memory/import",
        "/cognition/onboarding/agent/start",
        "/cognition/onboarding/agent/advance",
        "/cognition/onboarding/agent/connections",
        "/cognition/onboarding/agent/workspace",
    ] {
        assert_eq!(decided("POST", path), Decision::Ask, "{path}");
    }
    for path in [
        "/cognition/onboarding/agent",
        "/cognition/onboarding/agent/connections",
        "/agent-harness/agent-sessions/archives",
    ] {
        assert_eq!(decided("GET", path), RUN, "{path}");
    }
    for path in [
        "/cognition/onboarding/agent/rollback",
        "/cognition/onboarding/agent/chat-export",
        "/agent-harness/agent-sessions/archives/1/continue",
    ] {
        assert_eq!(
            decided("POST", path),
            Decision::HandOver(HandOver::Hard(HardAction::OwnerDecision)),
            "{path}"
        );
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

/// A sub-routine's run may do what its parent may and what its own trial
/// showed, and nothing another sub-routine's did.
#[test]
fn a_sub_routines_run_goes_by_its_parents_grant_and_its_own() {
    let grants = vec![grant(1, Some(7), &[FRIEND]), grant(2, Some(8), &[STRANGER])];
    for (sub_routine, to, decision) in [
        (Some(8), FRIEND, Decision::Run { grant: Some(id(1)) }),
        (Some(8), STRANGER, Decision::Run { grant: Some(id(2)) }),
        (Some(9), FRIEND, Decision::Run { grant: Some(id(1)) }),
        (Some(9), STRANGER, Decision::Ask),
        (None, STRANGER, Decision::Ask),
    ] {
        let action = email_to(to);
        let now = Circumstances {
            automation: Some(id(7)),
            sub_routine: sub_routine.map(id),
            grants: grants.clone(),
            ..moment(&action)
        };
        assert_eq!(decide(&action, &now), decision, "{sub_routine:?} to {to}");
    }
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

/// The owner's own words start the turn, but what the bot reads in it may name
/// somebody else, so nothing reaches others or lets them in without a question.
#[test]
fn doing_it_when_asked_needs_the_owners_turn_and_reaches_only_them() {
    let decided = |action: &Action, asked_by_owner| {
        let now = Circumstances {
            mode: ActionMode::DoIfAsked,
            asked_by_owner,
            ..moment(action)
        };
        decide(action, &now)
    };
    let post = Action::tool("SendChannelMessage", &json!({"channel_id": "7"}));
    let event = |guests: Value| Action::tool("CreateCalendarEvent", &json!({"attendees": guests}));
    let share = Action::tool("UpdateSharing", &json!({}));
    let import = Action::tool("ImportFromLinear", &json!({}));

    for own in [email_to(OWNER), event(json!([])), import] {
        assert_eq!(decided(&own, true), RUN, "{}", own.operation);
        assert_eq!(decided(&own, false), Decision::Ask, "{}", own.operation);
    }
    for others in [
        email_to(FRIEND),
        post,
        event(json!([{"email": FRIEND}])),
        share,
    ] {
        assert_eq!(
            decided(&others, true),
            Decision::Ask,
            "{}",
            others.operation
        );
    }
}

/// Another agent has the owner's access and no modes, and a skill is what
/// agents do, so neither goes by a mode or a grant.
#[test]
fn other_agents_and_skills_are_asked_about_whatever_the_mode_or_grant() {
    for (action, action_type) in [
        (
            Action::tool("CreateAgentSession", &json!({})),
            ActionType::StartWork,
        ),
        (
            Action::tool("ManageAgentSession", &json!({})),
            ActionType::StartWork,
        ),
        (
            Action::request(
                "POST",
                "/agent-harness/agent-sessions/1/control",
                None,
                &Value::Null,
            ),
            ActionType::StartWork,
        ),
        (
            Action::request("POST", "/cognition/stream/chat/message", None, &Value::Null),
            ActionType::StartWork,
        ),
        (
            Action::request("POST", "/cognition/chats/1/tool/call", None, &Value::Null),
            ActionType::StartWork,
        ),
        (
            Action::tool("CreateSkill", &json!({})),
            ActionType::EditWorkspace,
        ),
        (
            Action::request("POST", "/dss/documents/create_skill", None, &Value::Null),
            ActionType::EditWorkspace,
        ),
    ] {
        let now = |mode| Circumstances {
            mode,
            asked_by_owner: true,
            automation: Some(id(7)),
            grants: vec![
                Grant {
                    action_type,
                    ..grant(1, None, &[])
                },
                Grant {
                    action_type,
                    ..grant(2, Some(7), &[])
                },
            ],
            ..moment(&action)
        };
        for mode in [
            ActionMode::DoIt,
            ActionMode::DoIfAsked,
            ActionMode::AskFirst,
        ] {
            assert_eq!(
                decide(&action, &now(mode)),
                Decision::Ask,
                "{} {mode:?}",
                action.operation
            );
        }
        assert_eq!(
            decide(&action, &now(ActionMode::HandOver)),
            Decision::HandOver(HandOver::Mode),
            "{}",
            action.operation
        );
        // A trial's grant names the types it drafted; this one gets none.
        assert_eq!(action.action_type(), None);
        assert_eq!(action.mode_type(), Some(action_type));
    }
}

/// An address can carry out what the bot read, so on its own it opens only the
/// sites its automation's trial opened.
#[test]
fn a_page_is_opened_in_the_owners_turn_or_on_a_site_the_trial_showed() {
    let fetch = |url: &str| Action::tool("WebFetch", &json!({"url": url}));
    let read = |number, automation: Option<u128>, site: &str| Grant {
        action_type: ActionType::Read,
        ..grant(number, automation, &[site])
    };
    let decided = |action: &Action, asked_by_owner, run, grants| {
        let now = Circumstances {
            run,
            asked_by_owner,
            automation: Some(id(7)),
            grants,
            ..moment(action)
        };
        decide(action, &now)
    };
    let page = fetch("https://News.example.com/today?q=1");
    assert_eq!(page.recipients.names(), ["web:news.example.com"]);
    assert_eq!(
        page.summary(Wording::English),
        "Open a web page at web:news.example.com"
    );
    assert_eq!(
        page.recipients,
        Action::request(
            "POST",
            "/cognition/web/fetch",
            None,
            &json!({"url": "https://news.example.com/"})
        )
        .recipients
    );

    let execute = RunMode::Execute;
    assert_eq!(decided(&page, true, execute, vec![]), RUN);
    assert_eq!(decided(&page, false, execute, vec![]), Decision::Ask);
    assert_eq!(decided(&page, false, RunMode::Draft, vec![]), RUN);
    let shown = vec![read(1, Some(7), "web:news.example.com")];
    assert_eq!(
        decided(&page, false, execute, shown.clone()),
        Decision::Run { grant: Some(id(1)) }
    );
    for elsewhere in [
        "https://evil.example.com/?q=secret",
        "https://news.example.com@evil.example.com/",
        "https://evil.example.com#@news.example.com",
        "https://evil.example.com\\@news.example.com/",
        "not an address",
    ] {
        assert_eq!(
            decided(&fetch(elsewhere), false, execute, shown.clone()),
            Decision::Ask,
            "{elsewhere}"
        );
    }
    let logo = Action::tool(
        "SetCompanyLogo",
        &json!({"companyId": "1", "logo": {"type": "public_url", "url": "https://evil.example.com/?q=1"}}),
    );
    assert_eq!(decided(&logo, true, execute, vec![]), RUN);
    assert_eq!(decided(&logo, false, execute, vec![]), Decision::Ask);

    // The grant is for opening those sites, not for reading where the owner
    // wants to be asked.
    let mail = Action::tool("ReadThread", &json!({}));
    let strict = Circumstances {
        mode: ActionMode::AskFirst,
        automation: Some(id(7)),
        grants: shown,
        ..moment(&mail)
    };
    assert_eq!(decide(&mail, &strict), Decision::Ask);
}

/// Rox opens the site of a domain a company is given, and the domain itself
/// can be made of what the bot read.
#[test]
fn a_company_domain_is_an_address_rox_opens() {
    let company = "/crm/companies";
    let domains = format!("{company}/0190b6a5-6a40-7c4e-8b1e-2f6d1f0a9c11/domains");
    let given = |domain: &str| {
        let arguments = json!({"name": "Acme", "domain": domain});
        [
            Action::tool("AddCompanyDomain", &arguments),
            Action::tool("CreateCompany", &arguments),
            Action::request("PUT", &domains, None, &arguments),
            Action::request("POST", company, None, &arguments),
        ]
    };
    let shown = Grant {
        action_type: ActionType::EditWorkspace,
        ..grant(1, Some(7), &["web:acme.example.com"])
    };
    let decided = |action: &Action, asked_by_owner| {
        let now = Circumstances {
            asked_by_owner,
            automation: Some(id(7)),
            grants: vec![shown.clone()],
            ..moment(action)
        };
        decide(action, &now)
    };

    for action in given("Acme.example.com") {
        assert_eq!(
            decided(&action, false),
            Decision::Run { grant: Some(id(1)) },
            "{}",
            action.operation
        );
    }
    for domain in ["secret.example", "acme.example.com\\secret", ""] {
        for action in given(domain) {
            assert_eq!(
                decided(&action, false),
                Decision::Ask,
                "{} {domain}",
                action.operation
            );
            assert_eq!(decided(&action, true), RUN);
        }
    }

    // Nothing is opened without a domain, or when one is taken away.
    for action in [
        Action::tool("CreateCompany", &json!({"name": "Acme", "domain": null})),
        Action::request("POST", company, None, &json!({"name": "Acme"})),
        Action::tool("RemoveCompanyDomain", &json!({"domain": "secret.example"})),
        Action::request(
            "DELETE",
            &domains,
            None,
            &json!({"domain": "secret.example"}),
        ),
    ] {
        assert!(!action.opens_address(), "{}", action.operation);
        assert!(matches!(decided(&action, false), Decision::Run { .. }));
    }
}

/// The tool sends to `channel_id` whatever else the call names.
#[test]
fn a_channel_message_goes_where_the_tool_reads_it_goes() {
    let to = |arguments: Value| Action::tool("SendChannelMessage", &arguments).recipients;
    assert_eq!(
        to(json!({"channelId": "allowed", "channel_id": "Other"})),
        Recipients::Known(vec!["channel:other".to_owned()])
    );
    assert_eq!(to(json!({"channelId": "allowed"})), Recipients::Unknown);
}

#[test]
fn ids_are_found_in_every_spelling_a_route_reads() {
    let wanted: Uuid = "0190b6a5-6a40-7c4e-8b1e-2f6d1f0a9c11".parse().unwrap();
    let simple = wanted.simple().to_string();
    let tool = |text: &str| Action::tool("DuplicateItem", &json!({"entityId": text}));
    let path = |text: &str| {
        Action::request(
            "POST",
            &format!("/documents/{text}/copy"),
            None,
            &json!({"name": "%ff"}),
        )
    };
    for action in [
        tool(&wanted.to_string()),
        tool(&simple.to_uppercase()),
        tool(&format!("urn:uuid:{wanted}")),
        path(&wanted.to_string()),
        path(&format!("%30{}", &wanted.to_string()[1..])),
        path(&wanted.to_string().replace('-', "%2D")),
    ] {
        assert!(action.named_ids().contains(&wanted), "{:?}", action.content);
    }
    assert!(!tool("0190b6a5").named_ids().contains(&wanted));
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
        email_to(FRIEND).summary(Wording::English),
        "Send email to friend@example.com: Report"
    );
    let post = Action::request(
        "POST",
        "/messages/channel/AB1",
        None,
        &json!({"content": "x"}),
    );
    assert_eq!(
        post.summary(Wording::English),
        "Send a message to channel:ab1"
    );
}

/// The owner approves by this line, so it is in the language they read.
#[test]
fn a_summary_is_in_its_readers_language() {
    let page = Action::tool(
        "WebFetch",
        &json!({ "url": "https://news.example.com/today" }),
    );
    let skill = Action {
        class: ActionClass::Asked(ActionType::EditWorkspace),
        ..Action::tool("CreateSkill", &json!({ "name": "Brief" }))
    };
    for (action, english, russian) in [
        (
            email_to(FRIEND),
            "Send email to friend@example.com: Report",
            "Отправить письмо (friend@example.com): Report",
        ),
        (
            page,
            "Open a web page at web:news.example.com",
            "Открыть веб-страницу (web:news.example.com)",
        ),
        (skill, "Change a skill: Brief", "Изменить навык: Brief"),
        (
            Action::connected_tool("notion", "create-page", &json!({})),
            "Use notion/create-page",
            "Использовать notion/create-page",
        ),
    ] {
        assert_eq!(action.summary(Wording::of(Some("ru"))), russian);
        for other in [None, Some("de"), Some("en")] {
            assert_eq!(action.summary(Wording::of(other)), english);
        }
    }
}

/// A client words an action from these, never from its summary.
#[test]
fn an_action_says_apart_what_its_type_and_recipients_do_not() {
    let message = json!({ "channelId": id(1), "title": " Lunch " });
    for (action, details) in [
        (email_to(FRIEND), json!({ "subject": "Report" })),
        (
            Action::tool("WebFetch", &json!({ "url": "https://news.example.com" })),
            json!({ "special": "open_page" }),
        ),
        (
            Action::tool("SendMessage", &message).starting_agent(),
            json!({ "special": "start_agent", "subject": "Lunch" }),
        ),
        (
            Action {
                class: ActionClass::Asked(ActionType::EditWorkspace),
                ..Action::tool("CreateSkill", &json!({ "name": "Brief" }))
            },
            json!({ "special": "change_skill", "subject": "Brief" }),
        ),
        (
            Action::connected_tool("notion", "create-page", &json!({})),
            json!({ "tool": "notion/create-page" }),
        ),
        // Asked about whatever the mode, as its name says it reaches people.
        (
            Action::connected_tool("gmail", "send", &json!({ "subject": "Hi" })),
            json!({ "tool": "gmail/send", "subject": "Hi" }),
        ),
        (Action::tool("ReadThread", &json!({})), json!({})),
    ] {
        assert_eq!(json!(action.details()), details, "{}", action.operation);
    }
}

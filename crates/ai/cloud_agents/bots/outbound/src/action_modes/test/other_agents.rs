//! Work reaches another agent without saying so: by an assignee, a project, a
//! template or a message. Each is asked about as starting work.

use super::*;
use system_properties_core::model::SystemPropertyKey;

/// `agent` as Assignees and mentions name it.
fn named(agent: BotId) -> String {
    agent.into_storage_id().as_ref().to_owned()
}

/// Assignees set to `ids`, with the tool.
fn assign(ids: &[String]) -> Action {
    let references: Vec<_> = ids
        .iter()
        .map(|id| json!({"entityType": "user", "entityId": id}))
        .collect();
    let arguments = json!({
        "entity_id": Uuid::now_v7(),
        "entity_type": "document",
        "property_definition_id": SystemPropertyKey::ASSIGNEES_UUID,
        "entity_refs": references,
    });
    Action::tool("SetEntityProperty", &arguments)
}

/// Property `property` of a new task set to `value`, over HTTP.
fn put(property: Uuid, value: serde_json::Value) -> Action {
    let path = format!(
        "/dss/properties/entities/TASK/{}/{property}",
        Uuid::now_v7()
    );
    Action::request("PUT", &path, None, &json!({"value": value}))
}

fn reference(kind: &str, id: &str) -> serde_json::Value {
    json!({"type": "entity_reference", "reference": {"entity_type": kind, "entity_id": id}})
}

impl Rig {
    /// Assert that `action` is asked about, or recorded as asked about in an
    /// automation's run, as starting work.
    async fn asks_to_start_work(&self, action: &Action) {
        match self.review(action).await {
            Review::Ask(_) => {}
            Review::Stop(stop) => assert_eq!(stop.code, "waiting_for_owner", "{action:?}"),
            other => panic!("{action:?} was not asked about: {other:?}"),
        }
        let asked = self.modes.open_requests(&person(), self.bot).await.unwrap();
        assert_eq!(asked[0].operation, action.operation);
        assert_eq!(asked[0].content, action.content);
        assert_eq!(asked[0].action_type, Some(ActionType::StartWork));
        assert!(asked[0].summary.starts_with("Start or steer another agent"));
    }

    async fn project_assigned_to(&self, assignee: &str) -> Uuid {
        let project = Uuid::now_v7();
        let value = json!({"type": "EntityReference", "value": [
            {"entity_type": "USER", "entity_id": assignee},
        ]});
        sqlx::query(
            "INSERT INTO entity_properties (id, entity_id, entity_type, property_definition_id, values) VALUES ($1, $2, 'INITIATIVE', $3, $4)",
        )
        .bind(Uuid::now_v7())
        .bind(project.to_string())
        .bind(SystemPropertyKey::ASSIGNEES_UUID)
        .bind(value)
        .execute(&self.pool)
        .await
        .unwrap();
        project
    }

    async fn template(&self, table: &str, configuration: serde_json::Value) -> Uuid {
        let id = Uuid::now_v7();
        sqlx::query(&format!(
            "INSERT INTO {table} (id, user_id, name, configuration) VALUES ($1, $2, 'Template', $3)"
        ))
        .bind(id)
        .bind(OWNER)
        .bind(configuration)
        .execute(&self.pool)
        .await
        .unwrap();
        id
    }

    /// The owner's chat with `agent`.
    async fn chat_with(&self, agent: BotId) -> Uuid {
        let channel = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO comms_channels (id, name, channel_type, owner_id) VALUES ($1, 'Chat', 'private', $2)",
        )
        .bind(channel)
        .bind(OWNER)
        .execute(&self.pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO comms_channel_agents (channel_id, bot_id, kind, user_id) VALUES ($1, $2, 'direct', $3)",
        )
        .bind(channel)
        .bind(agent.as_uuid())
        .bind(OWNER)
        .execute(&self.pool)
        .await
        .unwrap();
        channel
    }
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn assigning_an_agent_is_asked_about_and_other_edits_are_not(pool: PgPool) {
    let rig = rig(pool).await;
    rig.set(ActionType::StartWork, ActionMode::DoIt).await;
    let other = insert_agent(&rig.pool, "cursor").await;
    let human = format!("macro|{FRIEND}");

    for agent in [other, bot_id::CODEX_BOT_ID, rig.bot] {
        let agent = named(agent);
        rig.asks_to_start_work(&assign(&[human.clone(), agent.clone()]))
            .await;
        let assignees = SystemPropertyKey::ASSIGNEES_UUID;
        rig.asks_to_start_work(&put(assignees, reference("USER", &agent)))
            .await;
        let values = json!([{"propertyId": assignees, "value": reference("USER", &agent)}]);
        for (path, body) in [
            (
                "/dss/documents/create_task",
                json!({"taskName": "Report", "propertyValues": values}),
            ),
            (
                "/dss/initiatives",
                json!({"name": "Launch", "propertyValues": values}),
            ),
        ] {
            rig.asks_to_start_work(&Action::request("POST", path, None, &body))
                .await;
        }
    }

    let mention =
        json!({"markdown": format!("Ask <m-user-mention>{}</m-user-mention>", named(other))});
    let text = format!("/dss/documents/{}/markdown", Uuid::now_v7());
    let status = Action::tool(
        "SetEntityProperty",
        &json!({
            "entity_id": Uuid::now_v7(),
            "entity_type": "document",
            "property_definition_id": SystemPropertyKey::Status.uuid(),
            "option_id": Uuid::now_v7(),
        }),
    );
    for ordinary in [
        assign(&[human]),
        assign(&[]),
        status,
        // Nothing reads the text of a document for agents to start.
        Action::request("PUT", &text, None, &mention),
    ] {
        assert!(rig.runs(&ordinary).await, "{ordinary:?}");
    }
}

/// A task takes the agent of a project it joins.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn joining_an_agents_project_is_asked_about(pool: PgPool) {
    let rig = rig(pool).await;
    let agents = rig.project_assigned_to(&named(bot_id::CODEX_BOT_ID)).await;
    let persons = rig.project_assigned_to(&format!("macro|{FRIEND}")).await;
    let join = |project: Uuid| {
        put(
            SystemPropertyKey::PROJECT_UUID,
            reference("INITIATIVE", &project.to_string()),
        )
    };
    rig.asks_to_start_work(&join(agents)).await;
    assert!(rig.runs(&join(persons)).await);

    let rename = Action::tool(
        "UpdateInitiative",
        &json!({"initiativeId": agents, "name": "Launch"}),
    );
    assert!(rig.runs(&rename).await, "nothing joins it");
}

/// A template says who gets the tasks made from it, itself or by the task
/// templates it names.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn applying_a_template_with_an_agent_is_asked_about(pool: PgPool) {
    let rig = rig(pool).await;
    let starter = |assignee: serde_json::Value, task: Option<Uuid>| {
        json!({"starterTasks": [
            {"assignee": assignee, "taskTemplateId": task, "configuration": {"title": "Report"}},
        ]})
    };
    let to = |id: &str| json!({"kind": "person", "user_id": id});
    let agent = named(bot_id::CODEX_BOT_ID);
    let defaults = json!({"defaults": [{
        "propertyId": SystemPropertyKey::ASSIGNEES_UUID,
        "value": reference("USER", &agent),
    }]});
    let by_task = rig.template("task_template", defaults).await;
    let nobody = json!({"kind": "unassigned"});
    for (configuration, asked) in [
        (starter(to(&agent), None), true),
        (starter(nobody.clone(), Some(by_task)), true),
        (starter(to("macro|friend@example.com"), None), false),
        (starter(nobody, Some(Uuid::now_v7())), false),
    ] {
        let template = rig.template("project_template", configuration).await;
        let body = json!({"templateId": template, "project": {"name": "Launch"}});
        let apply = Action::request("POST", "/dss/project_templates/apply", None, &body);
        if asked {
            rig.asks_to_start_work(&apply).await;
        } else {
            assert!(rig.runs(&apply).await);
        }
    }
}

/// A permission to post somewhere is none to start an agent there.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_grant_to_post_does_not_cover_calling_an_agent(pool: PgPool) {
    let rig = rig(pool).await;
    let other = insert_agent(&rig.pool, "cursor").await;
    let (channel, theirs, own) = (
        Uuid::now_v7(),
        rig.chat_with(other).await,
        rig.chat_with(rig.bot).await,
    );
    let automation = rig.automation().await;
    let allowed = AutomationAction {
        action_type: ActionType::SendMessage,
        recipients: [channel, theirs, own]
            .iter()
            .map(|id| format!("channel:{id}"))
            .collect(),
    };
    rig.modes
        .grant_automation(&person(), rig.bot, automation, &[allowed])
        .await
        .unwrap();
    rig.in_automation(automation);

    let with_tool = |channel: Uuid, content: &str| {
        let arguments = json!({"channel_id": channel, "content": content});
        Action::tool("SendChannelMessage", &arguments)
    };
    let with_code = |channel: Uuid, body: serde_json::Value| {
        Action::request(
            "POST",
            &format!("/dss/messages/channel/{channel}"),
            None,
            &body,
        )
    };
    let mention = |agent: BotId| {
        let user = json!({"userId": named(agent)});
        format!("<m-user-mention>{user}</m-user-mention> please do it")
    };
    for post in [
        with_tool(channel, &mention(other)),
        with_tool(channel, &mention(bot_id::ROX_AI_BOT_ID)),
        with_code(
            channel,
            json!({"content": "please", "mentions": [
                {"entity_type": "bot", "entity_id": named(other)},
            ]}),
        ),
        with_tool(theirs, "please do it"),
        with_code(theirs, json!({"content": "please do it"})),
    ] {
        rig.asks_to_start_work(&post).await;
    }
    for post in [
        with_tool(channel, "Done."),
        with_code(channel, json!({"content": "Done."})),
        with_tool(own, "Done."),
        with_tool(channel, &mention(rig.bot)),
        with_tool(
            channel,
            "<m-user-mention>macro|friend@example.com</m-user-mention>",
        ),
    ] {
        assert!(rig.runs(&post).await, "{post:?}");
    }
}

/// Both of the owner's choices hold for such a message: about messages, and
/// about starting work.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn what_the_owner_does_themselves_stays_theirs(pool: PgPool) {
    let rig = rig(pool).await;
    let post = Action::tool(
        "SendChannelMessage",
        &json!({"channel_id": "7", "content": named(bot_id::CODEX_BOT_ID)}),
    );
    for hers in [ActionType::SendMessage, ActionType::StartWork] {
        rig.set(hers, ActionMode::HandOver).await;
        assert_eq!(rig.stopped(&post).await, "handed_to_owner", "{hers}");
        rig.set(hers, ActionMode::AskFirst).await;
    }
    rig.asks_to_start_work(&post).await;
}

/// The approval is for that very request, and the request it lets through is
/// marked approved, which is what starts the other agent.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_approved_assignment_goes_through_as_approved(pool: PgPool) {
    let rig = rig(pool).await;
    let actions = BotProgramActions(rig.modes.clone());
    let agent = reference("USER", &named(bot_id::CODEX_BOT_ID));
    let body = json!({"value": agent});
    let path = format!(
        "/dss/properties/entities/TASK/{}/{}",
        Uuid::now_v7(),
        SystemPropertyKey::ASSIGNEES_UUID
    );
    let send = async || {
        let request = ProgramRequest {
            session: rig.session,
            method: "PUT",
            path: &path,
            query: None,
            body: &body,
        };
        actions.review(request).await.unwrap()
    };
    let ProgramVerdict::Refuse(refusal) = send().await else {
        panic!("it waits for the owner");
    };
    rig.modes
        .answer_request(&person(), rig.bot, refusal.request_id.unwrap(), true)
        .await
        .unwrap();
    assert_eq!(send().await, ProgramVerdict::Approved);
    assert!(matches!(send().await, ProgramVerdict::Refuse(_)));
}

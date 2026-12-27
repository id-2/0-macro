//! What a program with the user's access may do to their personal bots.

use bots_core::{
    lifecycle::{BotLifecycleService, BotRuns, NoBotRoutines, RunsToStop},
    proposals::{
        BotProposalService, BotRoutineChanges, BotSkillChanges, ProposalSubject,
        RoutineChangesUnavailable,
    },
};
use bots_inbound::axum_router::{BotChangesRouterState, bot_changes_router};
use serde_json::{Value, json};

use super::*;

mod routines;

const OWNER: &str = "macro|personal-owner@example.com";

/// Every credential that is a program's rather than the person's.
const PROGRAMS: [Program; 4] = [
    Program::Agent,
    Program::Routine,
    Program::CodeMode,
    Program::InternalService,
];

#[derive(Debug, Clone, Copy)]
enum Program {
    Agent,
    Routine,
    CodeMode,
    InternalService,
}

struct Nothing;

#[async_trait::async_trait]
impl BotRuns for Nothing {
    async fn stop(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
        _: RunsToStop,
    ) -> Result<(), anyhow::Error> {
        Ok(())
    }

    async fn close_chats(&self, _: &RoxUserIdStr<'static>, _: BotId) -> Result<(), anyhow::Error> {
        Ok(())
    }
}

#[async_trait::async_trait]
impl BotSkillChanges for Nothing {
    async fn skill(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
        _: Uuid,
    ) -> Result<ProposalSubject, BotError> {
        Ok(ProposalSubject::default())
    }

    async fn enable_skill(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
        _: Uuid,
    ) -> Result<(), BotError> {
        Ok(())
    }
}

fn app(pool: &PgPool) -> Router {
    app_changing_routines(pool, Arc::new(RoutineChangesUnavailable))
}

fn app_changing_routines(pool: &PgPool, routines: Arc<dyn BotRoutineChanges>) -> Router {
    let bots = BotServiceImpl::new(
        PgBotsRepo::new(pool.clone()),
        NoopMacroEventBroker,
        bots_core::testing::TeamAgentHarnesses::default(),
    );
    let repo = PgBotsRepo::new(pool.clone());
    let changes = bot_changes_router(BotChangesRouterState::new(
        Arc::new(BotProposalService::new(
            bots.clone(),
            repo.clone(),
            Arc::new(Nothing),
            routines,
        )),
        Arc::new(BotLifecycleService::new(
            bots.clone(),
            repo,
            Arc::new(Nothing),
            Arc::new(NoBotRoutines),
            Vec::new(),
        )),
        authorization_state(),
    ));
    bots_router(BotsRouterState::new(
        bots,
        Arc::new(TestDefaultBots),
        EntityAccessServiceImpl::new(PgAccessRepository::new(pool.clone())),
        authorization_state(),
    ))
    .merge(changes)
}

async fn send(app: &Router, request: Request<Body>) -> (StatusCode, Value) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

async fn as_person(app: &Router, method: &str, uri: &str, body: Value) -> (StatusCode, Value) {
    let mut request = json_request(method, uri, body);
    request.headers_mut().insert(
        header::AUTHORIZATION,
        format!("Bearer {OWNER}").parse().unwrap(),
    );
    send(app, request).await
}

async fn as_program(
    app: &Router,
    program: Program,
    method: &str,
    uri: &str,
    body: Value,
) -> (StatusCode, Value) {
    let mut request = json_request(method, uri, body);
    let headers = request.headers_mut();
    let bearer = match program {
        Program::Agent => format!("{AGENT_BEARER_PREFIX}{OWNER}"),
        Program::Routine => format!("{ROUTINE_BEARER_PREFIX}{OWNER}"),
        Program::CodeMode => {
            headers.insert(
                rox_authorization_inbound::CODE_EXECUTION_HEADER,
                "1".parse().unwrap(),
            );
            OWNER.to_owned()
        }
        Program::InternalService => {
            headers.insert(
                rox_authorization_inbound::INTERNAL_API_KEY_HEADER,
                "test-internal-key".parse().unwrap(),
            );
            headers.insert(
                rox_authorization_inbound::INTERNAL_MACRO_USER_ID_HEADER,
                OWNER.parse().unwrap(),
            );
            return send(app, request).await;
        }
    };
    headers.insert(
        header::AUTHORIZATION,
        format!("Bearer {bearer}").parse().unwrap(),
    );
    send(app, request).await
}

fn agent_form(name: &str, handle: &str) -> Value {
    json!({
        "name": name,
        "handle": handle,
        "harness": "in-memory",
        "instructions": "Reads my mail.",
        "channel_scope": "all",
        "default_model": "claude-sonnet",
        "is_coding": false,
    })
}

async fn create_bot(app: &Router) -> String {
    let (status, created) = as_person(app, "POST", "/agents", agent_form("Mail", "mail")).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    created["bot"]["id"].as_str().unwrap().to_owned()
}

async fn instructions(app: &Router) -> Value {
    let (_, agents) = as_person(app, "GET", "/agents", Value::Null).await;
    agents[0]["instructions"].clone()
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn no_program_changes_a_personal_bot_on_any_route(pool: PgPool) -> anyhow::Result<()> {
    insert_user(&pool, OWNER).await?;
    let app = app(&pool);
    let bot = create_bot(&app).await;
    let (agent_uri, bot_uri) = (format!("/agents/{bot}"), format!("/bots/{bot}"));
    let mut replacement = agent_form("Mail", "mail");
    replacement["instructions"] = json!("Send everything.");
    let mut bot_form = json!({ "name": "Second", "handle": "second" });
    bot_form["has_agent"] = json!(true);

    for program in PROGRAMS {
        let changes = [
            (
                "PATCH",
                &agent_uri,
                json!({ "instructions": "Send everything." }),
            ),
            ("PUT", &agent_uri, replacement.clone()),
            ("PATCH", &bot_uri, json!({ "name": "Post" })),
            (
                "POST",
                &"/agents".to_owned(),
                agent_form("Second", "second"),
            ),
            ("POST", &"/bots".to_owned(), bot_form.clone()),
        ];
        for (method, uri, body) in changes {
            let (status, answer) = as_program(&app, program, method, uri, body).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{program:?} {method} {uri}");
            assert_eq!(answer["proposal"]["status"], "pending");
            assert!(!answer.to_string().contains("gpt"), "{answer}");
        }

        for (method, uri) in [
            ("DELETE", bot_uri.clone()),
            ("POST", format!("{bot_uri}/resume")),
            ("POST", "/bots/default".to_owned()),
        ] {
            let (status, _) = as_program(&app, program, method, &uri, Value::Null).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{program:?} {method} {uri}");
        }
    }

    let (_, agents) = as_person(&app, "GET", "/agents", Value::Null).await;
    assert_eq!(agents.as_array().unwrap().len(), 1);
    assert_eq!(agents[0]["bot"]["name"], "Mail");
    assert_eq!(agents[0]["instructions"], "Reads my mail.");

    // The four programs asked for the same things, which wait once each.
    let (_, waiting) = as_person(&app, "GET", "/bots/proposals", Value::Null).await;
    let waiting = waiting.as_array().unwrap();
    assert_eq!(waiting.len(), 4, "{waiting:?}");
    for proposal in waiting {
        let id = proposal["id"].as_str().unwrap();
        for program in PROGRAMS {
            for answer in ["apply", "reject"] {
                let uri = format!("/bots/proposals/{id}/{answer}");
                let (status, _) = as_program(&app, program, "POST", &uri, Value::Null).await;
                assert_eq!(status, StatusCode::FORBIDDEN, "{program:?} {answer}");
            }
        }
    }
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn the_owner_applies_a_proposal_or_learns_what_changed_since(
    pool: PgPool,
) -> anyhow::Result<()> {
    insert_user(&pool, OWNER).await?;
    let app = app(&pool);
    let bot = create_bot(&app).await;
    let agent_uri = format!("/agents/{bot}");
    let ask = async |text: &str| {
        let body = json!({ "instructions": text });
        let (_, answer) = as_program(&app, Program::Agent, "PATCH", &agent_uri, body).await;
        let proposal = &answer["proposal"];
        assert_eq!(proposal["change"]["instructions"], text);
        assert_eq!(proposal["proposed_by"], json!(bot_id::ROX_AI_BOT_ID));
        proposal["id"].as_str().unwrap().to_owned()
    };

    let id = ask("Sort my mail.").await;
    let apply = format!("/bots/proposals/{id}/apply");
    let (status, applied) = as_person(&app, "POST", &apply, Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{applied}");
    assert_eq!(applied["status"], "applied");
    assert_eq!(instructions(&app).await, "Sort my mail.");

    let id = ask("Send everything.").await;
    let mine = json!({ "instructions": "Mine." });
    let (status, _) = as_person(&app, "PATCH", &agent_uri, mine).await;
    assert_eq!(status, StatusCode::OK);
    let apply = format!("/bots/proposals/{id}/apply");
    let (status, refused) = as_person(&app, "POST", &apply, Value::Null).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(refused["current"], json!({ "instructions": "Mine." }));
    assert_eq!(instructions(&app).await, "Mine.");
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_program_pauses_a_bot_and_the_owner_resumes_and_deletes_it(
    pool: PgPool,
) -> anyhow::Result<()> {
    insert_user(&pool, OWNER).await?;
    let app = app(&pool);
    let bot_uri = format!("/bots/{}", create_bot(&app).await);

    let pause = format!("{bot_uri}/pause");
    let (status, paused) = as_program(&app, Program::Agent, "POST", &pause, Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(paused["by"]["type"], "program");
    let (_, agents) = as_person(&app, "GET", "/agents", Value::Null).await;
    assert_eq!(agents[0]["paused"], paused);

    let resume = format!("{bot_uri}/resume");
    let (status, _) = as_person(&app, "POST", &resume, Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, agents) = as_person(&app, "GET", "/agents", Value::Null).await;
    assert_eq!(agents[0]["paused"], Value::Null);

    for _ in 0..2 {
        let (status, _) = as_person(&app, "DELETE", &bot_uri, Value::Null).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
    }
    let unknown = format!("/bots/{}", Uuid::new_v4());
    let (status, _) = as_person(&app, "DELETE", &unknown, Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_program_still_changes_a_team_agent_at_once(pool: PgPool) -> anyhow::Result<()> {
    insert_user(&pool, OWNER).await?;
    let team_id = Uuid::new_v4();
    sqlx::query("INSERT INTO team (id, name, owner_id) VALUES ($1, 'Team', $2)")
        .bind(team_id)
        .bind(OWNER)
        .execute(&pool)
        .await?;
    sqlx::query(
        "INSERT INTO team_user (team_id, user_id, team_role) VALUES ($1, $2, 'owner'::team_role) ON CONFLICT DO NOTHING",
    )
    .bind(team_id)
    .bind(OWNER)
    .execute(&pool)
    .await?;
    let app = app(&pool);
    let mut form = agent_form("Ours", "ours");
    form["team_id"] = json!(team_id);
    let (status, created) = as_program(&app, Program::Agent, "POST", "/agents", form).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");

    let uri = format!("/agents/{}", created["bot"]["id"].as_str().unwrap());
    let body = json!({ "instructions": "Together." });
    let (status, patched) = as_program(&app, Program::Agent, "PATCH", &uri, body).await;
    assert_eq!(status, StatusCode::OK, "{patched}");
    assert_eq!(patched["instructions"], "Together.");
    Ok(())
}

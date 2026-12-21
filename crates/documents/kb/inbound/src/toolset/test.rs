use std::sync::Arc;

use ai_toolset::{RequestContext, ToolSet};
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_user_id::user_id::RoxUserIdStr;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use super::{KbToolContext, kb_toolset};
use kb_core::{
    models::{CreateKbSmartGroupCommand, KbSmartGroupPredicate, KbSortDirection, KbSortField},
    ports::{InMemoryKbBlobStore, InMemoryKbRoutineRunner, KbService, NoopKbEmbedder},
    service::KbServiceImpl,
};
use kb_outbound::pg_kb_repo::PgKbRepo;

const ALICE: &str = "macro|mcp-alice@rox.one";
const BOB: &str = "macro|mcp-bob@rox.one";

async fn insert_user(pool: &PgPool, id: &str) {
    let rox_user_id = Uuid::now_v7();
    sqlx::query(
        r#"INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES ($1, $2, $2, $2) ON CONFLICT DO NOTHING"#,
    )
    .bind(rox_user_id)
    .bind(id)
    .execute(pool)
    .await
    .expect("rox_user insert");

    sqlx::query(
        r#"INSERT INTO "User" (id, email, rox_user_id) VALUES ($1, $1, $2) ON CONFLICT DO NOTHING"#,
    )
    .bind(id)
    .bind(rox_user_id)
    .execute(pool)
    .await
    .expect("user insert");
}

fn req(user: &str) -> RequestContext {
    RequestContext::new(RoxUserIdStr::try_from(user.to_owned()).unwrap())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn mcp_kb_toolset_executes_all_five_tools_and_denies_cross_workspace_access(pool: PgPool) {
    insert_user(&pool, ALICE).await;
    insert_user(&pool, BOB).await;

    let svc = Arc::new(KbServiceImpl::in_memory(PgKbRepo::new(pool)));
    let ctx = KbToolContext::new(svc.clone());
    let tools = kb_toolset::<
        KbServiceImpl<PgKbRepo, InMemoryKbBlobStore, NoopKbEmbedder, InMemoryKbRoutineRunner>,
    >();

    assert!(tools.tools.contains_key("kb_search"));
    assert!(tools.tools.contains_key("kb_get"));
    assert!(tools.tools.contains_key("kb_create"));
    assert!(tools.tools.contains_key("kb_tag"));
    assert!(tools.tools.contains_key("kb_smartgroup_run"));
    assert_eq!(tools.tools["kb_search"].annotations.title, "kb.search");
    assert_eq!(tools.tools["kb_get"].annotations.title, "kb.get");
    assert_eq!(tools.tools["kb_create"].annotations.title, "kb.create");
    assert_eq!(tools.tools["kb_tag"].annotations.title, "kb.tag");
    assert_eq!(
        tools.tools["kb_smartgroup_run"].annotations.title,
        "kb.smartgroup.run"
    );

    // 1. kb_create as Alice
    let created = tools
        .try_tool_call(
            ctx.clone(),
            req(ALICE),
            "kb_create",
            &json!({
                "title": "mcp-vector-note.md",
                "file_type": "md",
                "content": "Hybrid pgvector and GIN search design"
            }),
        )
        .await
        .expect("kb_create call")
        .expect("kb_create ok");
    let record_id = created["id"].as_str().unwrap().to_string();
    let record_uri = created["uri"].as_str().unwrap().to_string();
    assert_eq!(record_uri, format!("rox://kb/{record_id}"));

    // 2. kb_tag as Alice
    let tagged = tools
        .try_tool_call(
            ctx.clone(),
            req(ALICE),
            "kb_tag",
            &json!({
                "id": record_uri,
                "add": ["research", "mcp"]
            }),
        )
        .await
        .expect("kb_tag call")
        .expect("kb_tag ok");
    assert_eq!(tagged["tags"].as_array().unwrap().len(), 2);

    // 3. kb_search as Alice
    let searched = tools
        .try_tool_call(
            ctx.clone(),
            req(ALICE),
            "kb_search",
            &json!({
                "query": "pgvector",
                "tags": ["research"]
            }),
        )
        .await
        .expect("kb_search call")
        .expect("kb_search ok");
    assert_eq!(searched["total_count"].as_i64(), Some(1));
    assert!(searched["items"][0]["rank"].as_f64().unwrap() > 0.0);

    // 4. kb_get as Alice
    let fetched = tools
        .try_tool_call(
            ctx.clone(),
            req(ALICE),
            "kb_get",
            &json!({ "id": record_uri }),
        )
        .await
        .expect("kb_get call")
        .expect("kb_get ok");
    assert_eq!(fetched["name"].as_str(), Some("mcp-vector-note.md"));

    // 5. kb_smartgroup_run as Alice
    let sg = svc
        .create_smart_group(
            ALICE,
            CreateKbSmartGroupCommand {
                name: "MCP Research".into(),
                predicate: KbSmartGroupPredicate {
                    tag_names: vec!["research".into()],
                    ..Default::default()
                },
                sort: KbSortField::Rank,
                sort_direction: KbSortDirection::Desc,
                limit: Some(25),
                shared_team_id: None,
            },
        )
        .await
        .expect("create smart group");

    let sg_run = tools
        .try_tool_call(
            ctx.clone(),
            req(ALICE),
            "kb_smartgroup_run",
            &json!({ "id": sg.id }),
        )
        .await
        .expect("kb_smartgroup_run call")
        .expect("kb_smartgroup_run ok");
    assert_eq!(sg_run["total_count"].as_i64(), Some(1));

    // 6. Negative cross-workspace permission denial tests as Bob
    let bob_get = tools
        .try_tool_call(ctx.clone(), req(BOB), "kb_get", &json!({ "id": record_id }))
        .await
        .expect("kb_get dispatch");
    assert!(
        bob_get.is_err(),
        "Bob must be denied access to Alice's record"
    );

    let bob_tag = tools
        .try_tool_call(
            ctx.clone(),
            req(BOB),
            "kb_tag",
            &json!({ "id": record_id, "add": ["hack"] }),
        )
        .await
        .expect("kb_tag dispatch");
    assert!(
        bob_tag.is_err(),
        "Bob must be denied tagging Alice's record"
    );

    let bob_sg = tools
        .try_tool_call(
            ctx.clone(),
            req(BOB),
            "kb_smartgroup_run",
            &json!({ "id": sg.id }),
        )
        .await
        .expect("kb_smartgroup_run dispatch");
    assert!(
        bob_sg.is_err(),
        "Bob must be denied running Alice's Smart Group"
    );

    let bob_search = tools
        .try_tool_call(ctx, req(BOB), "kb_search", &json!({ "query": "pgvector" }))
        .await
        .expect("kb_search dispatch")
        .expect("kb_search ok");
    assert_eq!(bob_search["total_count"].as_i64(), Some(0));
}

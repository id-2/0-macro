use super::*;
use filter_ast::Expr;
use item_filters::ast::{
    agent_session::AgentSessionLiteral, calendar_event::CalendarEventLiteral, chat::ChatLiteral,
    document::DocumentLiteral, project::ProjectLiteral,
};
use pagination_types::{CursorVal, CursorWithValAndFilter, Query, SimpleSortMethod};
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

/// Every statement on a closed pool fails, so an `Ok` page ran none.
async fn closed_repo() -> PgSoupRepo {
    let pool = PgPool::connect_lazy("postgres://soup@localhost/closed").unwrap();
    pool.close().await;
    PgSoupRepo::new(ReadOnlyPool(pool))
}

fn nil<T>(literal: impl Fn(Uuid) -> T) -> Option<Arc<Expr<T>>> {
    Some(Arc::new(Expr::val(literal(Uuid::nil()))))
}

/// The CRM record tabs' base filter: every main-leg source pinned to the nil
/// id, with agent sessions pinned the way Home pins them. `project` is the
/// parent pin those tabs send, or the self pin GraphQL and Tasks send.
fn pinned_to_nothing(project: fn(Uuid) -> ProjectLiteral) -> EntityFilterAst {
    EntityFilterAst {
        calendar_event_filter: nil(CalendarEventLiteral::Id),
        document_filter: nil(DocumentLiteral::Id),
        chat_filter: nil(ChatLiteral::ChatId),
        project_filter: nil(project),
        agent_session_filter: nil(AgentSessionLiteral::Id),
        ..EntityFilterAst::default()
    }
}

fn request(filter: EntityFilterAst, follow_up: bool) -> SimpleSortRequest<'static> {
    let query = if follow_up {
        Query::Cursor(CursorWithValAndFilter {
            id: Uuid::from_u128(1),
            limit: 50,
            val: CursorVal {
                sort_type: SimpleSortMethod::UpdatedAt,
                last_val: chrono::DateTime::from_timestamp(1_700_000_000, 0).unwrap(),
            },
            filter,
        })
    } else {
        Query::Sort(SimpleSortMethod::UpdatedAt, filter)
    };
    SimpleSortRequest {
        limit: 50,
        cursor: SimpleSortQuery::ItemsFilter(query),
        user_id: RoxUserIdStr::parse_from_str("macro|user@example.com").unwrap(),
    }
}

#[tokio::test]
async fn sources_pinned_to_nothing_run_no_statement() {
    let repo = closed_repo().await;
    for project in [ProjectLiteral::ProjectId, ProjectLiteral::ProjectIdSelf] {
        for follow_up in [false, true] {
            let page = repo
                .expanded_generic_cursor_soup_with_projection(request(
                    pinned_to_nothing(project),
                    follow_up,
                ))
                .await
                .expect("a page pinned to nothing must not reach the database");
            assert!(page.is_empty());
        }
    }
}

#[tokio::test]
async fn any_source_left_open_still_queries() {
    let repo = closed_repo().await;
    let open: [fn(&mut EntityFilterAst); 5] = [
        |filter| filter.calendar_event_filter = None,
        |filter| filter.document_filter = None,
        |filter| filter.chat_filter = None,
        |filter| filter.project_filter = None,
        |filter| {
            filter.agent_session_filter = Some(Arc::new(Expr::val(AgentSessionLiteral::Include)))
        },
    ];
    for (index, open) in open.into_iter().enumerate() {
        let mut filter = pinned_to_nothing(ProjectLiteral::ProjectId);
        open(&mut filter);
        let result = repo
            .expanded_generic_cursor_soup_with_projection(request(filter, false))
            .await;
        assert!(result.is_err(), "source {index} must still be queried");
    }
}

/// Documents and threads come back in one map, each under its own id.
#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn withheld_documents_and_threads_are_reported_together(pool: PgPool) {
    let [document, open_document, thread] = [1, 2, 3].map(Uuid::from_u128);
    sqlx::raw_sql(
        r#"
        INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES
            ('a0000000-0000-0000-0000-000000000001', 'owner', 'owner@example.com', 'cus_1'),
            ('a0000000-0000-0000-0000-000000000002', 'helper', 'helper@agents.macro.invalid', 'cus_2');
        INSERT INTO "User" (id, email, rox_user_id) VALUES
            ('macro|owner@example.com', 'owner@example.com', 'a0000000-0000-0000-0000-000000000001'),
            ('macro|helper@agents.macro.invalid', 'helper@agents.macro.invalid', 'a0000000-0000-0000-0000-000000000002');
        INSERT INTO "Document" (id, name, owner) VALUES
            ('00000000-0000-0000-0000-000000000001', 'Kept', 'macro|owner@example.com'),
            ('00000000-0000-0000-0000-000000000002', 'Own', 'macro|helper@agents.macro.invalid');
        INSERT INTO email_links (id, rox_id, fusionauth_user_id, email_address, provider, is_primary) VALUES
            ('a1000000-0000-0000-0000-000000000001', 'macro|owner@example.com',
             'a0000000-0000-0000-0000-000000000001', 'owner@example.com', 'GMAIL', true);
        INSERT INTO email_threads (id, link_id) VALUES
            ('00000000-0000-0000-0000-000000000003', 'a1000000-0000-0000-0000-000000000001');
        INSERT INTO agent_object_access_defaults
            (agent_user_id, user_id, object_kind, level, external_model) VALUES
            ('macro|helper@agents.macro.invalid', 'macro|owner@example.com', 'document', 'discover', true),
            ('macro|helper@agents.macro.invalid', 'macro|owner@example.com', 'email_message', 'hidden', true);
        "#,
    )
    .execute(&pool)
    .await
    .unwrap();

    let withheld = PgSoupRepo::new(ReadOnlyPool(pool))
        .withheld_from_agent(
            RoxUserIdStr::parse_from_str("macro|helper@agents.macro.invalid").unwrap(),
            &[document, open_document],
            &[thread],
        )
        .await
        .unwrap();
    assert_eq!(
        withheld,
        [
            (document, AccessLevel::Discover),
            (thread, AccessLevel::Hidden)
        ]
        .into()
    );
}

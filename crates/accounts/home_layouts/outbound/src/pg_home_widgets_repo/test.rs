use home_layouts_core::ports::HomeWidgetsRepo;
use home_layouts_core::widgets::{
    HomeSurface, HomeSurfaceReport, HomeWidgetAction, HomeWidgetActionCount, HomeWidgetActionTotal,
    HomeWidgetSettings, HomeWidgetSettingsPatch, HomeWidgetSighting, HomeWidgetState,
    HomeWidgetTrackingPatch, HomeWidgets, HomeWorkspace, MAIL_WIDGET, MailWidgetPatch,
    SESSIONS_WIDGET, SessionsWidgetPatch,
};
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_user_id::cowlike::CowLike;
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::{Pool, Postgres};

use super::PgHomeWidgetsRepo;

fn user(id: &str) -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str(id)
        .expect("valid user id")
        .into_owned()
}

fn tracking(actions: Option<bool>, workspace: Option<bool>) -> HomeWidgetSettingsPatch {
    HomeWidgetSettingsPatch {
        tracking: Some(HomeWidgetTrackingPatch { actions, workspace }),
        ..Default::default()
    }
}

fn report(surface: HomeSurface, used: &[(HomeWidgetAction, u16)]) -> HomeSurfaceReport {
    HomeSurfaceReport {
        surface,
        widgets: vec![
            HomeWidgetSighting {
                id: SESSIONS_WIDGET.to_string(),
                state: Some(HomeWidgetState::Empty),
            },
            HomeWidgetSighting {
                id: "my-tasks".to_string(),
                state: None,
            },
        ],
        actions: used
            .iter()
            .map(|&(action, count)| HomeWidgetActionCount {
                widget: MAIL_WIDGET.to_string(),
                action,
                count,
            })
            .collect(),
        workspace: Some(HomeWorkspace {
            views: vec!["email".to_string()],
            connected_apps: vec!["linear".to_string()],
        }),
    }
}

fn total(action: HomeWidgetAction, count: i64) -> HomeWidgetActionTotal {
    HomeWidgetActionTotal {
        widget: MAIL_WIDGET.to_string(),
        action,
        count,
    }
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../fixtures", scripts("home_widget_owners"))
)]
async fn changes_add_up_and_stay_with_their_person(pool: Pool<Postgres>) -> anyhow::Result<()> {
    let repo = PgHomeWidgetsRepo::new(pool);
    let first = user("macro|first@example.com");
    let second = user("macro|second@example.com");
    assert_eq!(repo.read(&first).await?, HomeWidgets::default());

    repo.change(
        &first,
        &HomeWidgetSettingsPatch {
            mail: Some(MailWidgetPatch {
                incoming: Some(false),
                rows: Some(3),
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .await?;
    let settings = repo
        .change(
            &first,
            &HomeWidgetSettingsPatch {
                mail: Some(MailWidgetPatch {
                    rows: Some(8),
                    ..Default::default()
                }),
                sessions: Some(SessionsWidgetPatch {
                    finished: Some(false),
                    ..Default::default()
                }),
                ..Default::default()
            },
        )
        .await?;

    let mut expected = HomeWidgetSettings::default();
    expected.mail.incoming = false;
    expected.mail.rows = 8;
    expected.sessions.finished = false;
    assert_eq!(settings, expected);
    assert_eq!(repo.read(&first).await?.settings, expected);
    assert_eq!(repo.read(&second).await?, HomeWidgets::default());
    Ok(())
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../fixtures", scripts("home_widget_owners"))
)]
async fn only_places_and_states_are_kept_without_a_choice(
    pool: Pool<Postgres>,
) -> anyhow::Result<()> {
    let repo = PgHomeWidgetsRepo::new(pool);
    let first = user("macro|first@example.com");
    let sent = report(HomeSurface::Phone, &[(HomeWidgetAction::Approve, 2)]);

    repo.record(&first, &sent).await?;

    let seen = repo.read(&first).await?;
    assert_eq!(seen.surfaces.len(), 1);
    assert_eq!(seen.surfaces[0].surface, HomeSurface::Phone);
    assert_eq!(seen.surfaces[0].widgets, sent.widgets);
    assert_eq!(seen.surfaces[0].workspace, None);
    assert_eq!(seen.actions, []);
    Ok(())
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../fixtures", scripts("home_widget_owners"))
)]
async fn a_choice_collects_and_turning_it_off_deletes(pool: Pool<Postgres>) -> anyhow::Result<()> {
    let repo = PgHomeWidgetsRepo::new(pool);
    let first = user("macro|first@example.com");
    let second = user("macro|second@example.com");
    for person in [&first, &second] {
        repo.change(person, &tracking(Some(true), Some(true)))
            .await?;
        repo.record(
            person,
            &report(
                HomeSurface::Desktop,
                &[
                    (HomeWidgetAction::PrepareDraft, 1),
                    (HomeWidgetAction::OpenItem, 3),
                ],
            ),
        )
        .await?;
    }
    let sent = report(HomeSurface::Browser, &[(HomeWidgetAction::PrepareDraft, 4)]);
    repo.record(&first, &sent).await?;

    let seen = repo.read(&first).await?;
    let surfaces: Vec<_> = seen.surfaces.iter().map(|seen| seen.surface).collect();
    assert_eq!(surfaces, [HomeSurface::Browser, HomeSurface::Desktop]);
    assert_eq!(seen.surfaces[0].workspace, sent.workspace);
    assert_eq!(
        seen.actions,
        [
            total(HomeWidgetAction::PrepareDraft, 5),
            total(HomeWidgetAction::OpenItem, 3),
        ]
    );

    repo.change(&first, &tracking(Some(false), None)).await?;
    let seen = repo.read(&first).await?;
    assert_eq!(seen.actions, []);
    assert_eq!(seen.surfaces[0].workspace, sent.workspace);

    repo.change(&first, &tracking(None, Some(false))).await?;
    let seen = repo.read(&first).await?;
    assert_eq!(seen.surfaces.len(), 2);
    assert!(seen.surfaces.iter().all(|seen| seen.workspace.is_none()));

    // The other person's stay.
    let other = repo.read(&second).await?;
    assert_eq!(other.actions.len(), 2);
    assert!(other.surfaces[0].workspace.is_some());
    Ok(())
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../fixtures", scripts("home_widget_owners"))
)]
async fn actions_leave_after_thirty_days(pool: Pool<Postgres>) -> anyhow::Result<()> {
    let repo = PgHomeWidgetsRepo::new(pool.clone());
    let first = user("macro|first@example.com");
    repo.change(&first, &tracking(Some(true), None)).await?;
    sqlx::query!(
        r#"
        INSERT INTO home_widget_action (user_id, widget_id, action, day, uses)
        VALUES ($1, $2, 'approve', CURRENT_DATE - 29, 1), ($1, $2, 'approve', CURRENT_DATE - 30, 7)
        "#,
        first.as_ref(),
        MAIL_WIDGET,
    )
    .execute(&pool)
    .await?;

    assert_eq!(
        repo.read(&first).await?.actions,
        [total(HomeWidgetAction::Approve, 1)]
    );
    repo.record(
        &first,
        // Nothing was used since, and the old day still leaves.
        &report(HomeSurface::Phone, &[]),
    )
    .await?;

    let days = sqlx::query_scalar!(r#"SELECT COUNT(*) as "count!" FROM home_widget_action"#)
        .fetch_one(&pool)
        .await?;
    assert_eq!(days, 1);
    Ok(())
}

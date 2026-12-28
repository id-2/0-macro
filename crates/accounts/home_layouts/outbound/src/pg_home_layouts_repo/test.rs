use home_layouts_core::models::{HomeLayout, HomeWidgetPlacement, HomeWidgetSpan};
use home_layouts_core::ports::{HomeLayoutOwner, HomeLayoutsRepo, StoredHomeLayouts};
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_user_id::cowlike::CowLike;
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::{Pool, Postgres};
use uuid::Uuid;

use super::{
    GlobalLayoutChange, GlobalLayoutError, PgHomeLayoutsRepo, global_layout, replace_global_layout,
};

const TEAM: Uuid = Uuid::from_u128(7);

fn user(id: &str) -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str(id)
        .expect("valid user id")
        .into_owned()
}

fn layout(ids: &[&str]) -> HomeLayout {
    HomeLayout {
        widgets: ids
            .iter()
            .map(|id| HomeWidgetPlacement {
                id: id.to_string(),
                enabled: true,
                span: HomeWidgetSpan::TwoThirds,
            })
            .collect(),
    }
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../fixtures", scripts("home_layout_owners"))
)]
async fn each_owner_has_one_layout_and_keeps_its_order(pool: Pool<Postgres>) -> anyhow::Result<()> {
    let repo = PgHomeLayoutsRepo::new(pool.clone());
    let first = user("macro|first@test.com");
    let second = user("macro|second@test.com");

    let none = repo.applicable(&first, Some(TEAM)).await?;
    assert_eq!(none, StoredHomeLayouts::default());

    let own = HomeLayoutOwner::User(first.clone());
    repo.replace(&own, &layout(&["ask-rox"])).await?;
    repo.replace(&own, &layout(&["my-tasks", "ask-rox"]))
        .await?;
    repo.replace(&HomeLayoutOwner::Team(TEAM), &layout(&["team-chats"]))
        .await?;

    assert_eq!(
        repo.applicable(&first, Some(TEAM)).await?,
        StoredHomeLayouts {
            personal: Some(layout(&["my-tasks", "ask-rox"])),
            team: Some(layout(&["team-chats"])),
            global: None,
        }
    );
    // Another person never sees the first one's layout, nor a team's they
    // are not on.
    assert_eq!(
        repo.applicable(&second, None).await?,
        StoredHomeLayouts::default()
    );

    repo.delete(&own).await?;
    repo.delete(&own).await?;
    let after = repo.applicable(&first, Some(TEAM)).await?;
    assert_eq!(after.personal, None);
    assert_eq!(after.team, Some(layout(&["team-chats"])));

    Ok(())
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../fixtures", scripts("home_layout_owners"))
)]
async fn the_installation_default_follows_the_callers_transaction(
    pool: Pool<Postgres>,
) -> anyhow::Result<()> {
    let mut tx = pool.begin().await?;
    replace_global_layout(&mut tx, Some(layout(&["ask-rox"]))).await?;
    tx.rollback().await?;

    let mut tx = pool.begin().await?;
    assert_eq!(global_layout(&mut tx).await?, None);
    replace_global_layout(&mut tx, Some(layout(&["ask-rox"]))).await?;
    let change = replace_global_layout(&mut tx, Some(layout(&["my-tasks"]))).await?;
    assert_eq!(
        change,
        GlobalLayoutChange {
            previous: Some(layout(&["ask-rox"])),
            current: Some(layout(&["my-tasks"])),
        }
    );
    tx.commit().await?;

    let repo = PgHomeLayoutsRepo::new(pool.clone());
    let person = user("macro|second@test.com");
    assert_eq!(
        repo.applicable(&person, None).await?.global,
        Some(layout(&["my-tasks"]))
    );

    let mut tx = pool.begin().await?;
    let refused = replace_global_layout(&mut tx, Some(layout(&[]))).await;
    assert!(matches!(refused, Err(GlobalLayoutError::Layout(_))));
    replace_global_layout(&mut tx, None).await?;
    tx.commit().await?;
    assert_eq!(repo.applicable(&person, None).await?.global, None);

    Ok(())
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../fixtures", scripts("home_layout_owners"))
)]
async fn a_deleted_team_takes_its_default_with_it(pool: Pool<Postgres>) -> anyhow::Result<()> {
    let repo = PgHomeLayoutsRepo::new(pool.clone());
    repo.replace(&HomeLayoutOwner::Team(TEAM), &layout(&["team-chats"]))
        .await?;

    sqlx::query!("DELETE FROM team WHERE id = $1", TEAM)
        .execute(&pool)
        .await?;

    let left = repo
        .applicable(&user("macro|first@test.com"), Some(TEAM))
        .await?;
    assert_eq!(left.team, None);

    Ok(())
}

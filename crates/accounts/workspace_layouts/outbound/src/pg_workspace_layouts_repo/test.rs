use futures::future::join_all;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::{Pool, Postgres};
use uuid::Uuid;

use super::PgWorkspaceLayoutsRepo;
use workspace_layouts_core::models::{
    WorkspaceLayout, WorkspaceLayoutPatch, WorkspaceLayoutState, WorkspaceLayoutTab,
};
use workspace_layouts_core::ports::{StoreOutcome, WorkspaceLayoutsRepo};

const FIRST: Uuid = Uuid::from_u128(1);
const SECOND: Uuid = Uuid::from_u128(2);

fn user(id: &str) -> RoxUserIdStr<'_> {
    RoxUserIdStr::parse_from_str(id).expect("valid user id")
}

fn layout(id: Uuid, name: &str) -> WorkspaceLayout {
    WorkspaceLayout {
        id,
        name: name.to_string(),
        state: WorkspaceLayoutState {
            active_tab: 1,
            tabs: vec![
                WorkspaceLayoutTab {
                    title: None,
                    url: "/home".to_string(),
                    pane_count: 1,
                    sizes: vec![],
                },
                WorkspaceLayoutTab {
                    title: Some("Диск".to_string()),
                    url: "/home/~/drive?layout=c2pp".to_string(),
                    pane_count: 2,
                    sizes: vec![vec![0.3, 0.7]],
                },
            ],
        },
    }
}

fn rename(name: &str) -> WorkspaceLayoutPatch {
    WorkspaceLayoutPatch {
        name: Some(name.to_string()),
        state: None,
    }
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../fixtures", scripts("layout_users"))
)]
async fn a_saved_layout_reads_back_whole_and_only_for_its_owner(pool: Pool<Postgres>) {
    let repo = PgWorkspaceLayoutsRepo::new(pool);
    let owner = user("macro|first@test.com");
    let other = user("macro|second@test.com");
    let research = layout(FIRST, "Исследования");

    // A retried create stores one layout, also at the limit.
    for _ in 0..2 {
        assert_eq!(
            repo.create(&owner, &research, 1).await.unwrap(),
            StoreOutcome::Stored(research.clone())
        );
    }

    assert_eq!(repo.list(&owner).await.unwrap(), vec![research.clone()]);
    assert_eq!(repo.list(&other).await.unwrap(), vec![]);

    // Another person's id reaches neither an update nor a delete.
    assert_eq!(
        repo.update(&other, FIRST, &rename("Taken over"))
            .await
            .unwrap(),
        StoreOutcome::Refused
    );
    repo.delete(&other, FIRST).await.unwrap();
    assert_eq!(repo.list(&owner).await.unwrap(), vec![research]);

    repo.delete(&owner, FIRST).await.unwrap();
    assert_eq!(repo.list(&owner).await.unwrap(), vec![]);
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../fixtures", scripts("layout_users"))
)]
async fn names_are_unique_per_person_and_the_limit_holds(pool: Pool<Postgres>) {
    let repo = PgWorkspaceLayoutsRepo::new(pool);
    let owner = user("macro|first@test.com");
    let other = user("macro|second@test.com");

    repo.create(&owner, &layout(FIRST, "Research"), 2)
        .await
        .unwrap();
    assert_eq!(
        repo.create(&owner, &layout(SECOND, "research"), 2)
            .await
            .unwrap(),
        StoreOutcome::NameTaken
    );
    assert_eq!(
        repo.create(&other, &layout(FIRST, "Research"), 2)
            .await
            .unwrap(),
        StoreOutcome::Stored(layout(FIRST, "Research"))
    );

    repo.create(&owner, &layout(SECOND, "Development"), 2)
        .await
        .unwrap();
    assert_eq!(
        repo.create(&owner, &layout(Uuid::from_u128(3), "Third"), 2)
            .await
            .unwrap(),
        StoreOutcome::Refused
    );

    // A rename keeps the tabs, and cannot take another layout's name.
    assert_eq!(
        repo.update(&owner, SECOND, &rename("RESEARCH"))
            .await
            .unwrap(),
        StoreOutcome::NameTaken
    );
    assert_eq!(
        repo.update(&owner, SECOND, &rename("Разработка"))
            .await
            .unwrap(),
        StoreOutcome::Stored(layout(SECOND, "Разработка"))
    );
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../fixtures", scripts("layout_users"))
)]
async fn concurrent_creates_keep_the_limit_and_agree_on_a_retry(pool: Pool<Postgres>) {
    let repo = PgWorkspaceLayoutsRepo::new(pool);
    let owner = user("macro|first@test.com");
    let retried = layout(FIRST, "Research");

    let same = join_all((0..5).map(|_| repo.create(&owner, &retried, 3))).await;
    for outcome in same {
        assert_eq!(outcome.unwrap(), StoreOutcome::Stored(retried.clone()));
    }

    let others: Vec<_> = (2..10)
        .map(|n| layout(Uuid::from_u128(n), &format!("Layout {n}")))
        .collect();
    let outcomes = join_all(others.iter().map(|new| repo.create(&owner, new, 3))).await;
    let refused = outcomes
        .into_iter()
        .filter(|outcome| matches!(outcome, Ok(StoreOutcome::Refused)))
        .count();

    assert_eq!(refused, 6);
    assert_eq!(repo.list(&owner).await.unwrap().len(), 3);
}

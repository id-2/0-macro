use rox_user_id::cowlike::CowLike;
use std::sync::Mutex;

use entity_access_core::models::{
    Entity, EntityAccessAuth, EntityPermission, EntityType, TeamRole,
};

use super::*;
use crate::models::{HomeWidgetPlacement, HomeWidgetSpan};

const TEAM: Uuid = Uuid::from_u128(7);

#[derive(Default)]
struct FakeRepo {
    stored: StoredHomeLayouts,
    asked_team: Mutex<Option<Option<Uuid>>>,
    written: Mutex<Vec<(HomeLayoutOwner, HomeLayout)>>,
}

impl HomeLayoutsRepo for FakeRepo {
    type Err = std::io::Error;

    async fn applicable(
        &self,
        _user_id: &RoxUserIdStr<'_>,
        team_id: Option<Uuid>,
    ) -> Result<StoredHomeLayouts, Self::Err> {
        *self.asked_team.lock().unwrap() = Some(team_id);
        Ok(self.stored.clone())
    }

    async fn replace(&self, owner: &HomeLayoutOwner, layout: &HomeLayout) -> Result<(), Self::Err> {
        self.written
            .lock()
            .unwrap()
            .push((owner.clone(), layout.clone()));
        Ok(())
    }

    async fn delete(&self, _owner: &HomeLayoutOwner) -> Result<(), Self::Err> {
        Ok(())
    }
}

fn user() -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str("macro|first@test.com")
        .expect("valid user id")
        .into_owned()
}

fn receipt<P: RequiredPermission>(role: TeamRole) -> EntityAccessReceipt<P> {
    EntityAccessReceipt::try_new(
        EntityAccessAuth::Authenticated(user()),
        Entity {
            entity_id: TEAM.to_string(),
            entity_type: EntityType::Team,
        },
        EntityPermission::TeamRole { role },
    )
    .expect("the role satisfies the receipt")
}

fn layout(id: &str) -> HomeLayout {
    HomeLayout {
        widgets: vec![HomeWidgetPlacement {
            id: id.to_string(),
            enabled: true,
            span: HomeWidgetSpan::Full,
        }],
    }
}

#[tokio::test]
async fn only_a_team_admin_is_told_they_can_edit_the_default() {
    for (role, can_edit) in [
        (TeamRole::Member, false),
        (TeamRole::Admin, true),
        (TeamRole::Owner, true),
    ] {
        let service = HomeLayoutsServiceImpl::new(FakeRepo::default());
        let layouts = service
            .applicable(&user(), Some(receipt(role)))
            .await
            .unwrap();

        assert_eq!(layouts.can_edit_team, can_edit, "{role:?}");
        assert_eq!(layouts.team_id, Some(TEAM));
        assert_eq!(*service.repo.asked_team.lock().unwrap(), Some(Some(TEAM)));
    }
}

#[tokio::test]
async fn a_person_without_a_team_still_gets_the_installation_default() {
    let service = HomeLayoutsServiceImpl::new(FakeRepo {
        stored: StoredHomeLayouts {
            global: Some(layout("ask-rox")),
            ..StoredHomeLayouts::default()
        },
        ..FakeRepo::default()
    });
    let layouts = service.applicable(&user(), None).await.unwrap();

    assert_eq!(layouts.global, Some(layout("ask-rox")));
    assert!(!layouts.can_edit_team);
    assert_eq!(layouts.team_id, None);
}

#[tokio::test]
async fn an_invalid_layout_is_never_stored() {
    let service = HomeLayoutsServiceImpl::new(FakeRepo::default());

    let refused = service
        .save_team(receipt(TeamRole::Owner), HomeLayout { widgets: vec![] })
        .await;

    assert!(matches!(refused, Err(HomeLayoutError::Invalid(_))));
    assert!(service.repo.written.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_team_default_is_written_for_the_receipts_team() {
    let service = HomeLayoutsServiceImpl::new(FakeRepo::default());

    service
        .save_team(receipt(TeamRole::Admin), layout("my-tasks"))
        .await
        .unwrap();

    assert_eq!(
        *service.repo.written.lock().unwrap(),
        vec![(HomeLayoutOwner::Team(TEAM), layout("my-tasks"))]
    );
}

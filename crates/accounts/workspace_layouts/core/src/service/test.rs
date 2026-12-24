use std::convert::Infallible;
use std::sync::{Arc, Mutex};

use rox_user_id::user_id::RoxUserIdStr;
use uuid::Uuid;

use super::WorkspaceLayoutsServiceImpl;
use crate::models::{
    WorkspaceLayout, WorkspaceLayoutError, WorkspaceLayoutPatch, WorkspaceLayoutState,
    WorkspaceLayoutTab,
};
use crate::ports::{StoreOutcome, WorkspaceLayoutsRepo, WorkspaceLayoutsService};

const USER: &str = "macro|user@rox.one";

fn user() -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str(USER).expect("valid user id")
}

/// Stores what it is given, or refuses every write.
#[derive(Clone, Default)]
struct FakeRepo {
    refuse: bool,
    stored: Arc<Mutex<Vec<WorkspaceLayout>>>,
}

impl WorkspaceLayoutsRepo for FakeRepo {
    type Err = Infallible;

    async fn list(&self, _: &RoxUserIdStr<'_>) -> Result<Vec<WorkspaceLayout>, Self::Err> {
        Ok(self.stored.lock().expect("lock").clone())
    }

    async fn create(
        &self,
        _: &RoxUserIdStr<'_>,
        layout: &WorkspaceLayout,
        _: i64,
    ) -> Result<StoreOutcome, Self::Err> {
        if self.refuse {
            return Ok(StoreOutcome::Refused);
        }
        self.stored.lock().expect("lock").push(layout.clone());
        Ok(StoreOutcome::Stored(layout.clone()))
    }

    async fn update(
        &self,
        _: &RoxUserIdStr<'_>,
        _: Uuid,
        _: &WorkspaceLayoutPatch,
    ) -> Result<StoreOutcome, Self::Err> {
        Ok(StoreOutcome::Refused)
    }

    async fn delete(&self, _: &RoxUserIdStr<'_>, _: Uuid) -> Result<(), Self::Err> {
        Ok(())
    }
}

fn tab(url: &str) -> WorkspaceLayoutTab {
    WorkspaceLayoutTab {
        title: Some("Drive".to_string()),
        url: url.to_string(),
        pane_count: 2,
        sizes: vec![vec![0.25, 0.75]],
    }
}

fn layout(name: &str, tab: WorkspaceLayoutTab) -> WorkspaceLayout {
    WorkspaceLayout {
        id: Uuid::nil(),
        name: name.to_string(),
        state: WorkspaceLayoutState {
            active_tab: 0,
            tabs: vec![tab],
        },
    }
}

#[tokio::test]
async fn stores_the_trimmed_name() {
    let service = WorkspaceLayoutsServiceImpl::new(FakeRepo::default());

    let stored = service
        .create(&user(), layout("  Исследования ", tab("/home/~/drive")))
        .await
        .unwrap();

    assert_eq!(stored.name, "Исследования");
}

#[tokio::test]
async fn refuses_names_and_tabs_the_app_could_not_save() {
    let repo = FakeRepo::default();
    let service = WorkspaceLayoutsServiceImpl::new(repo.clone());
    let too_long = "я".repeat(101);

    for name in ["  ", too_long.as_str(), "a\0b"] {
        let result = service.create(&user(), layout(name, tab("/home"))).await;
        assert!(matches!(result, Err(WorkspaceLayoutError::InvalidName)));
    }

    let missing_active = WorkspaceLayout {
        state: WorkspaceLayoutState {
            active_tab: 1,
            tabs: vec![tab("/home")],
        },
        ..layout("Research", tab("/home"))
    };
    let zero_size = WorkspaceLayoutTab {
        sizes: vec![vec![0.0, 1.0]],
        ..tab("/home")
    };
    let too_many_sizes = WorkspaceLayoutTab {
        sizes: vec![vec![0.5; 65]; 2],
        ..tab("/home")
    };
    for invalid in [
        layout("Research", tab("https://example.com")),
        layout("Research", tab("//example.com")),
        layout("Research", tab("/\\example.com")),
        layout("Research", zero_size),
        layout("Research", too_many_sizes),
        missing_active,
    ] {
        let result = service.create(&user(), invalid).await;
        assert!(matches!(result, Err(WorkspaceLayoutError::InvalidState(_))));
    }

    assert!(repo.stored.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_refused_write_is_the_limit_on_create_and_a_missing_layout_on_update() {
    let service = WorkspaceLayoutsServiceImpl::new(FakeRepo {
        refuse: true,
        ..FakeRepo::default()
    });

    let created = service
        .create(&user(), layout("Research", tab("/home")))
        .await;
    assert!(matches!(created, Err(WorkspaceLayoutError::LimitReached)));

    let patch = WorkspaceLayoutPatch {
        name: Some("Development".to_string()),
        state: None,
    };
    let updated = service.update(&user(), Uuid::nil(), patch).await;
    assert!(matches!(updated, Err(WorkspaceLayoutError::NotFound)));
}

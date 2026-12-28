use std::sync::Mutex;

use ai_toolset::schema::generate_validated_input_schema;
use ai_toolset::{AsyncTool, ServiceContext};
use entity_access_core::ports::NoOpEntityAccessService;
use home_layouts_core::models::{HomeLayout, HomeWidgetPlacement, HomeWidgetSpan};
use home_layouts_core::ports::{
    HomeLayoutOwner, HomeLayoutsRepo, HomeWidgetsRepo, StoredHomeLayouts,
};
use home_layouts_core::service::{HomeLayoutsServiceImpl, HomeWidgetsServiceImpl};
use home_layouts_core::widgets::{
    HomeSurfaceReport, HomeWidgetSettings, HomeWidgetSettingsPatch, HomeWidgets,
};
use rox_user_id::cowlike::CowLike;
use rox_user_id::user_id::RoxUserIdStr;
use serde_json::json;
use uuid::Uuid;

use super::*;

/// Both repositories, for one person.
#[derive(Clone, Default)]
struct FakeRepo {
    layouts: Arc<Mutex<StoredHomeLayouts>>,
    changes: Arc<Mutex<Vec<serde_json::Value>>>,
}

impl HomeLayoutsRepo for FakeRepo {
    type Err = std::io::Error;

    async fn applicable(
        &self,
        _user_id: &RoxUserIdStr<'_>,
        _team_id: Option<Uuid>,
    ) -> Result<StoredHomeLayouts, Self::Err> {
        Ok(self.layouts.lock().unwrap().clone())
    }

    async fn replace(&self, owner: &HomeLayoutOwner, layout: &HomeLayout) -> Result<(), Self::Err> {
        assert_eq!(owner, &HomeLayoutOwner::User(user()));
        self.layouts.lock().unwrap().personal = Some(layout.clone());
        Ok(())
    }

    async fn delete(&self, _owner: &HomeLayoutOwner) -> Result<(), Self::Err> {
        Ok(())
    }
}

impl HomeWidgetsRepo for FakeRepo {
    type Err = std::io::Error;

    async fn read(&self, _user_id: &RoxUserIdStr<'_>) -> Result<HomeWidgets, Self::Err> {
        Ok(HomeWidgets::default())
    }

    async fn change(
        &self,
        user_id: &RoxUserIdStr<'_>,
        patch: &HomeWidgetSettingsPatch,
    ) -> Result<HomeWidgetSettings, Self::Err> {
        assert_eq!(user_id, &user());
        let patch = serde_json::to_value(patch)?;
        let settings = serde_json::from_value(patch.clone())?;
        self.changes.lock().unwrap().push(patch);
        Ok(settings)
    }

    async fn record(
        &self,
        _user_id: &RoxUserIdStr<'_>,
        _report: &HomeSurfaceReport,
    ) -> Result<(), Self::Err> {
        Ok(())
    }
}

type Context = HomeWidgetsToolContext<
    HomeLayoutsServiceImpl<FakeRepo>,
    HomeWidgetsServiceImpl<FakeRepo>,
    NoOpEntityAccessService,
>;

fn user() -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str("macro|first@example.com")
        .expect("valid user id")
        .into_owned()
}

fn context(repo: &FakeRepo) -> ServiceContext<Context> {
    ServiceContext(HomeWidgetsToolContext {
        layouts: Arc::new(HomeLayoutsServiceImpl::new(repo.clone())),
        widgets: Arc::new(HomeWidgetsServiceImpl::new(repo.clone())),
        access: Arc::new(NoOpEntityAccessService),
    })
}

async fn configure(
    repo: &FakeRepo,
    args: serde_json::Value,
) -> ToolResult<ConfigureHomeWidgetsResponse> {
    serde_json::from_value::<ConfigureHomeWidgets>(args)
        .expect("valid arguments")
        .call(context(repo), RequestContext::new(user()))
        .await
}

fn placed(id: &str, enabled: bool) -> HomeWidgetPlacement {
    HomeWidgetPlacement {
        id: id.to_string(),
        enabled,
        span: HomeWidgetSpan::Half,
    }
}

#[test]
fn the_schemas_offer_the_settings_and_never_the_tracking_choices() {
    let configure = generate_validated_input_schema::<ConfigureHomeWidgets>().unwrap();
    assert_eq!(configure.name, "ConfigureHomeWidgets");
    let schema = serde_json::to_string(&configure.schema).unwrap();
    for field in ["needsReply", "drafts", "nextSteps", "rows", "places"] {
        assert!(schema.contains(field), "the schema lacks {field}");
    }
    assert!(!schema.contains("\"tracking\"") && !schema.contains("\"workspace\""));
    let sneaked = json!({"tracking": {"actions": true}});
    assert!(serde_json::from_value::<ConfigureHomeWidgets>(sneaked).is_err());

    let read = generate_validated_input_schema::<ReadHomeWidgets>().unwrap();
    assert_eq!(read.name, "ReadHomeWidgets");
}

#[tokio::test]
async fn configuring_changes_the_settings_and_puts_the_widget_on_home() {
    let repo = FakeRepo::default();
    repo.layouts.lock().unwrap().global = Some(HomeLayout {
        widgets: vec![placed("ask-rox", true)],
    });

    let response = configure(
        &repo,
        json!({
            "mail": {"incoming": false, "rows": 3},
            "places": [{"widget": "mail", "shown": true}],
        }),
    )
    .await
    .unwrap();

    assert!(!response.settings.mail.incoming);
    assert!(response.mail_shown && !response.sessions_shown);
    assert_eq!(
        *repo.changes.lock().unwrap(),
        [json!({"mail": {"incoming": false, "rows": 3}})]
    );
    // The default in effect becomes the person's own, with the widget added.
    assert_eq!(
        repo.layouts.lock().unwrap().personal,
        Some(HomeLayout {
            widgets: vec![placed("ask-rox", true), placed("mail-assistant", true)],
        })
    );
}

#[tokio::test]
async fn both_widgets_can_move_in_one_call() {
    let repo = FakeRepo::default();
    repo.layouts.lock().unwrap().personal = Some(HomeLayout {
        widgets: vec![placed("mail-assistant", true)],
    });

    let response = configure(
        &repo,
        json!({"places": [
            {"widget": "mail", "shown": false},
            {"widget": "sessions", "shown": true, "width": "full"},
        ]}),
    )
    .await
    .unwrap();

    assert!(!response.mail_shown && response.sessions_shown);
    let personal = repo.layouts.lock().unwrap().personal.clone().unwrap();
    assert_eq!(personal.widgets[0], placed("mail-assistant", false));
    assert_eq!(personal.widgets[1].span, HomeWidgetSpan::Full);
}

#[tokio::test]
async fn a_refused_setting_leaves_home_as_it_was() {
    let repo = FakeRepo::default();

    let error = configure(
        &repo,
        json!({
            "sessions": {"rows": 50},
            "places": [{"widget": "sessions", "shown": true}],
        }),
    )
    .await
    .unwrap_err();

    assert!(error.description.contains("1 to 10 rows"));
    assert!(repo.changes.lock().unwrap().is_empty());
    assert_eq!(repo.layouts.lock().unwrap().personal, None);
}

#[tokio::test]
async fn reading_says_which_widgets_are_on_home() {
    let repo = FakeRepo::default();
    repo.layouts.lock().unwrap().team = Some(HomeLayout {
        widgets: vec![
            placed("session-review", true),
            placed("mail-assistant", false),
        ],
    });

    let response = ReadHomeWidgets {}
        .call(context(&repo), RequestContext::new(user()))
        .await
        .unwrap();

    assert_eq!(response.settings, HomeWidgetSettings::default());
    assert!(response.sessions_shown && !response.mail_shown);
    assert!(response.surfaces.is_empty() && response.actions.is_empty());
}

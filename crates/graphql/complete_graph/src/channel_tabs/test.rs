use super::*;
use async_graphql::{EmptySubscription, Request, Response, Schema};

struct QueryRoot;

#[Object]
impl QueryRoot {
    async fn channel_tabs(
        &self,
        ctx: &Context<'_>,
        channel_id: ID,
    ) -> async_graphql::Result<Vec<GraphqlChannelTab>> {
        list_channel_tabs(ctx, channel_id).await
    }
}

/// Channel roles keyed by viewer; anyone else is refused.
struct StubAccess {
    channel_id: Uuid,
    roles: HashMap<RoxUserIdStr<'static>, ChannelTabRole>,
}

#[async_graphql::async_trait::async_trait]
impl ChannelTabsAccess for StubAccess {
    async fn channel_role(
        &self,
        viewer: &RoxUserIdStr<'static>,
        channel_id: Uuid,
    ) -> Result<ChannelTabRole, AccessError> {
        if channel_id != self.channel_id {
            return Err(AccessError::Unauthorized);
        }
        self.roles
            .get(viewer)
            .copied()
            .ok_or(AccessError::Unauthorized)
    }
}

/// Storage whose every call fails with a database error.
struct FailingStorage;

#[async_graphql::async_trait::async_trait]
impl ChannelTabsApi for FailingStorage {
    async fn list_tabs(&self, _: Uuid) -> Result<Vec<ChannelTab>, ChannelTabError> {
        Err(storage_error(sqlx::Error::ColumnNotFound(
            "secret_column".to_owned(),
        )))
    }

    async fn create_tab(
        &self,
        _: Uuid,
        _: DomainCreateInput,
    ) -> Result<ChannelTab, ChannelTabError> {
        Err(storage_error(sqlx::Error::PoolTimedOut))
    }

    async fn reorder_tabs(
        &self,
        _: Uuid,
        _: Vec<Uuid>,
    ) -> Result<Vec<ChannelTab>, ChannelTabError> {
        Err(storage_error(sqlx::Error::PoolTimedOut))
    }

    async fn delete_tab(&self, _: Uuid, _: Uuid) -> Result<bool, ChannelTabError> {
        Err(storage_error(sqlx::Error::PoolTimedOut))
    }
}

struct Harness {
    schema: Schema<QueryRoot, ChannelTabsMutationRoot, EmptySubscription>,
    channel_id: Uuid,
}

fn user(name: &str) -> RoxUserIdStr<'static> {
    RoxUserIdStr::try_from_email(&format!("{name}@example.com")).unwrap()
}

impl Harness {
    fn new() -> Self {
        Self::with_storage(Arc::new(InMemoryChannelTabsService::default()))
    }

    fn with_storage(storage: Arc<dyn ChannelTabsApi>) -> Self {
        let channel_id = Uuid::now_v7();
        let access: Arc<dyn ChannelTabsAccess> = Arc::new(StubAccess {
            channel_id,
            roles: HashMap::from([
                (user("owner"), ChannelTabRole::Owner),
                (user("admin"), ChannelTabRole::Admin),
                (user("member"), ChannelTabRole::Member),
                (user("colleague"), ChannelTabRole::Member),
                (user("guest"), ChannelTabRole::Guest),
            ]),
        });
        let schema = Schema::build(QueryRoot, ChannelTabsMutationRoot, EmptySubscription)
            .data(storage)
            .data(access)
            .finish();
        Self { schema, channel_id }
    }

    async fn run(&self, viewer: Option<&str>, document: String) -> Response {
        let mut request = Request::new(document);
        if let Some(name) = viewer {
            request = request.data(user(name));
        }
        self.schema.execute(request).await
    }

    async fn list(&self, viewer: Option<&str>) -> Response {
        let channel_id = self.channel_id;
        self.run(
            viewer,
            format!(r#"{{ channelTabs(channelId: "{channel_id}") {{ id title }} }}"#),
        )
        .await
    }

    async fn create(&self, viewer: Option<&str>) -> Response {
        let channel_id = self.channel_id;
        let entity_id = Uuid::now_v7();
        self.run(
            viewer,
            format!(
                r#"mutation {{ createChannelTab(input: {{ channelId: "{channel_id}", kind: "document", title: "  Spec  ", targetEntityId: "{entity_id}" }}) {{ id title }} }}"#
            ),
        )
        .await
    }

    async fn reorder(&self, viewer: Option<&str>, tab_id: &str) -> Response {
        let channel_id = self.channel_id;
        self.run(
            viewer,
            format!(
                r#"mutation {{ reorderChannelTabs(input: {{ channelId: "{channel_id}", orderedIds: ["{tab_id}"] }}) {{ id }} }}"#
            ),
        )
        .await
    }

    async fn delete(&self, viewer: Option<&str>, tab_id: &str) -> Response {
        let channel_id = self.channel_id;
        self.run(
            viewer,
            format!(
                r#"mutation {{ deleteChannelTab(channelId: "{channel_id}", tabId: "{tab_id}") }}"#
            ),
        )
        .await
    }

    async fn created_by(&self, viewer: &str) -> String {
        let data = ok(self.create(Some(viewer)).await);
        data["createChannelTab"]["id"].as_str().unwrap().to_owned()
    }
}

fn ok(response: Response) -> serde_json::Value {
    assert!(response.errors.is_empty(), "{:?}", response.errors);
    response.data.into_json().unwrap()
}

fn assert_refused(response: &Response, code: &str) {
    assert_eq!(response.errors.len(), 1, "{response:?}");
    assert_eq!(
        response.errors[0]
            .extensions
            .as_ref()
            .and_then(|extensions| extensions.get("code")),
        Some(&async_graphql::Value::from(code)),
    );
}

#[tokio::test]
async fn anonymous_and_outside_viewers_are_refused_everywhere() {
    let harness = Harness::new();
    let tab_id = harness.created_by("member").await;

    for (viewer, code) in [(None, "UNAUTHENTICATED"), (Some("outsider"), "FORBIDDEN")] {
        assert_refused(&harness.list(viewer).await, code);
        assert_refused(&harness.create(viewer).await, code);
        assert_refused(&harness.reorder(viewer, &tab_id).await, code);
        assert_refused(&harness.delete(viewer, &tab_id).await, code);
    }

    let tabs = ok(harness.list(Some("member")).await);
    assert_eq!(tabs["channelTabs"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn view_only_viewers_read_but_do_not_change_tabs() {
    let harness = Harness::new();
    let tab_id = harness.created_by("member").await;

    let tabs = ok(harness.list(Some("guest")).await);
    assert_eq!(tabs["channelTabs"][0]["title"], "Spec");
    assert_refused(&harness.create(Some("guest")).await, "FORBIDDEN");
    assert_refused(&harness.reorder(Some("guest"), &tab_id).await, "FORBIDDEN");
    assert_refused(&harness.delete(Some("guest"), &tab_id).await, "FORBIDDEN");
}

#[tokio::test]
async fn tabs_are_deleted_by_their_creator_or_a_channel_admin() {
    let harness = Harness::new();

    for deleter in ["member", "admin", "owner"] {
        let tab_id = harness.created_by("member").await;
        assert_refused(
            &harness.delete(Some("colleague"), &tab_id).await,
            "FORBIDDEN",
        );
        ok(harness.reorder(Some("colleague"), &tab_id).await);
        let deleted = ok(harness.delete(Some(deleter), &tab_id).await);
        assert_eq!(deleted["deleteChannelTab"], true);
        let again = ok(harness.delete(Some(deleter), &tab_id).await);
        assert_eq!(again["deleteChannelTab"], false);
    }
}

#[tokio::test]
async fn unsafe_links_are_invalid() {
    let harness = Harness::new();
    let channel_id = harness.channel_id;
    let response = harness
        .run(
            Some("member"),
            format!(
                r#"mutation {{ createChannelTab(input: {{ channelId: "{channel_id}", kind: "external_link", title: "Bad", targetUrl: "javascript:alert(1)" }}) {{ id }} }}"#
            ),
        )
        .await;
    assert_refused(&response, "INVALID");
}

#[tokio::test]
async fn built_in_kinds_cannot_be_created() {
    let harness = Harness::new();
    let channel_id = harness.channel_id;
    for kind in ["chat", "files", "tasks"] {
        let response = harness
            .run(
                Some("owner"),
                format!(
                    r#"mutation {{ createChannelTab(input: {{ channelId: "{channel_id}", kind: "{kind}", title: "Chat" }}) {{ id }} }}"#
                ),
            )
            .await;
        assert_refused(&response, "INVALID");
    }
}

#[tokio::test]
async fn storage_failures_do_not_reach_the_client() {
    let harness = Harness::with_storage(Arc::new(FailingStorage));
    let response = harness.list(Some("member")).await;
    assert_refused(&response, "INTERNAL");
    assert!(!format!("{response:?}").contains("secret_column"));
}

#[test]
fn only_channel_permissions_map_to_a_tab_role() {
    for (role, expected) in [
        (ParticipantRole::Owner, ChannelTabRole::Owner),
        (ParticipantRole::Admin, ChannelTabRole::Admin),
        (ParticipantRole::Member, ChannelTabRole::Member),
    ] {
        assert_eq!(
            tab_role(&EntityPermission::ChannelRole { role }).unwrap(),
            expected
        );
    }
    assert_eq!(
        tab_role(&EntityPermission::ChannelViewOnly).unwrap(),
        ChannelTabRole::Guest
    );
    assert!(
        tab_role(&EntityPermission::AccessLevel {
            access_level: entity_access_core::models::AccessLevel::Owner,
        })
        .is_err()
    );
}

//! A link to a marked fragment names its document and a message or discussion.
//! Without access to the document, no read route may reach the messages.
use super::*;
use axum::{
    body::{Body, to_bytes},
    http::Request,
};
use entity_access_core::models::{
    AccessError, AccessLevel, BotAccessScope, CallChannelInfo, EntityPermission, TeamRole,
    UserTeamInfo,
};
use messages_core::{
    api::{MessageCommands, MessageReader},
    service::{MessageView, MessageWrite},
};
use model_user::UserContext;
use rootcause::Report;
use rox_authorization_core::models::{
    AuthorizedUserApiKey, InternalIdentityClaims, RoxAuthorizationError, ValidatedCredential,
};
use rox_user_id::{
    lowercased::Lowercase,
    user_id::{RoxUserId, RoxUserIdStr},
};
use std::sync::Mutex;
use tower::ServiceExt;

const READER: &str = "macro|reader@example.com";
const DOCUMENT: Uuid = Uuid::from_u128(1);
const MESSAGE: Uuid = Uuid::from_u128(2);

#[derive(Clone)]
struct SignedIn;

impl RoxAuthorizationService for SignedIn {
    async fn authorize(&self, _: &str) -> Result<UserContext, Report<RoxAuthorizationError>> {
        Ok(UserContext {
            user_id: READER.into(),
            fusion_user_id: "fusion-reader".into(),
            organization_id: None,
            permissions: None,
        })
    }
    async fn authorize_identity(
        &self,
        token: &str,
    ) -> Result<ValidatedCredential, Report<RoxAuthorizationError>> {
        Ok(ValidatedCredential::session(self.authorize(token).await?))
    }
    async fn authorize_user_api_key(
        &self,
        _: &str,
    ) -> Result<AuthorizedUserApiKey, Report<RoxAuthorizationError>> {
        unimplemented!()
    }
    async fn authorize_internal(
        &self,
        _: &str,
        _: InternalIdentityClaims,
    ) -> Result<Option<UserContext>, Report<RoxAuthorizationError>> {
        unimplemented!()
    }
}

/// Grants or refuses the document to everyone.
#[derive(Clone)]
struct DocumentAccess {
    granted: bool,
}

impl EntityAccessService for DocumentAccess {
    async fn generate_entity_access_receipt<T: RequiredPermission>(
        &self,
        _: &RoxUserId<Lowercase<'_>>,
        _: Option<i64>,
        entity_id: &str,
        entity_type: EntityType,
    ) -> Result<EntityAccessReceipt<T>, AccessError> {
        assert_eq!(
            (entity_type, entity_id),
            (EntityType::Document, DOCUMENT.to_string().as_str())
        );
        if !self.granted {
            return Err(AccessError::Unauthorized);
        }
        Ok(EntityAccessReceipt::dangerously_assert_authenticated_user(
            READER.to_string().try_into().unwrap(),
            entity_id,
            entity_type,
        ))
    }
    async fn generate_bot_entity_access_receipt<T: RequiredPermission>(
        &self,
        _: bot_id::BotId,
        _: BotAccessScope,
        _: &str,
        _: EntityType,
    ) -> Result<EntityAccessReceipt<T>, AccessError> {
        unimplemented!()
    }
    async fn get_access_level(
        &self,
        _: Option<&RoxUserId<Lowercase<'_>>>,
        _: &str,
        _: EntityType,
    ) -> Result<Option<AccessLevel>, AccessError> {
        unimplemented!()
    }
    async fn check_access(
        &self,
        _: Option<&RoxUserId<Lowercase<'_>>>,
        _: &str,
        _: EntityType,
        _: AccessLevel,
    ) -> Result<AccessLevel, AccessError> {
        unimplemented!()
    }
    async fn check_public_access(
        &self,
        _: &str,
        _: EntityType,
        _: AccessLevel,
    ) -> Result<AccessLevel, AccessError> {
        unimplemented!()
    }
    async fn get_entity_permission(
        &self,
        _: Option<&RoxUserId<Lowercase<'_>>>,
        _: &str,
        _: EntityType,
        _: Option<i64>,
    ) -> Result<EntityPermission, AccessError> {
        unimplemented!()
    }
    async fn get_crm_entity_permission_with_team(
        &self,
        _: Option<&RoxUserId<Lowercase<'_>>>,
        _: &str,
        _: EntityType,
    ) -> Result<(EntityPermission, Uuid, TeamRole), AccessError> {
        unimplemented!()
    }
    async fn get_users_by_entity(
        &self,
        _: &str,
        _: EntityType,
    ) -> Result<Vec<RoxUserIdStr<'static>>, AccessError> {
        unimplemented!()
    }
    async fn get_call_channel(&self, _: &Uuid) -> Result<Option<CallChannelInfo>, AccessError> {
        unimplemented!()
    }
    async fn get_call_channel_by_channel_id(
        &self,
        _: &Uuid,
    ) -> Result<Option<CallChannelInfo>, AccessError> {
        unimplemented!()
    }
    async fn get_user_team(
        &self,
        _: &RoxUserId<Lowercase<'_>>,
    ) -> Result<Option<UserTeamInfo>, AccessError> {
        unimplemented!()
    }
}

/// Records which reads got past the access check.
#[derive(Default)]
struct RecordedReads(Mutex<Vec<&'static str>>);

impl RecordedReads {
    fn read<T>(&self, name: &'static str) -> Result<T, MessageError> {
        self.0.lock().unwrap().push(name);
        Err(MessageError::NotFound)
    }
}

#[async_trait::async_trait]
impl MessageReader for RecordedReads {
    async fn get(
        &self,
        _: EntityAccessReceipt<MessageView>,
        _: Uuid,
    ) -> Result<Message, MessageError> {
        self.read("get")
    }
    async fn get_thread(
        &self,
        _: EntityAccessReceipt<MessageView>,
        _: Uuid,
    ) -> Result<MessageThread, MessageError> {
        self.read("get_thread")
    }
    async fn timeline(
        &self,
        _: EntityAccessReceipt<MessageView>,
        _: MessageTimelineQuery,
    ) -> Result<MessagePage, MessageError> {
        self.read("timeline")
    }
    async fn timeline_entries(
        &self,
        _: EntityAccessReceipt<MessageView>,
        _: MessageTimelineQuery,
    ) -> Result<MessageTimelinePage, MessageError> {
        self.read("timeline_entries")
    }
    async fn preceding(
        &self,
        _: EntityAccessReceipt<MessageView>,
        _: Uuid,
        _: u16,
    ) -> Result<Vec<Message>, MessageError> {
        self.read("preceding")
    }
    async fn resolve_legacy(
        &self,
        _: EntityAccessReceipt<MessageView>,
        _: i64,
        _: bool,
    ) -> Result<Message, MessageError> {
        self.read("resolve_legacy")
    }
    async fn parent_of(&self, _: Uuid) -> Result<Option<MessageParent>, MessageError> {
        self.read("parent_of")
    }
}

#[async_trait::async_trait]
impl MessageCommands for RecordedReads {
    async fn post(
        &self,
        _: EntityAccessReceipt<MessageWrite>,
        _: PostMessage,
    ) -> Result<Message, MessageError> {
        unimplemented!()
    }
    async fn post_from_event(
        &self,
        _: EntityAccessReceipt<MessageWrite>,
        _: Uuid,
        _: PostMessage,
    ) -> Result<Message, MessageError> {
        unimplemented!()
    }
    async fn patch(
        &self,
        _: EntityAccessReceipt<MessageWrite>,
        _: Uuid,
        _: MessagePatch,
    ) -> Result<Message, MessageError> {
        unimplemented!()
    }
    async fn delete(
        &self,
        _: EntityAccessReceipt<MessageWrite>,
        _: Uuid,
        _: Option<String>,
    ) -> Result<Message, MessageError> {
        unimplemented!()
    }
    async fn react(
        &self,
        _: EntityAccessReceipt<MessageWrite>,
        _: Uuid,
        _: String,
        _: bool,
        _: Option<String>,
    ) -> Result<Message, MessageError> {
        unimplemented!()
    }
    async fn typing(
        &self,
        _: EntityAccessReceipt<MessageWrite>,
        _: Option<Uuid>,
        _: bool,
        _: Option<String>,
    ) -> Result<(), MessageError> {
        unimplemented!()
    }
    async fn patch_thread(
        &self,
        _: EntityAccessReceipt<MessageWrite>,
        _: Uuid,
        _: ThreadPatch,
    ) -> Result<ThreadState, MessageError> {
        unimplemented!()
    }
    async fn move_thread(
        &self,
        _: EntityAccessReceipt<MessageWrite>,
        _: EntityAccessReceipt<MessageWrite>,
        _: Uuid,
        _: ThreadMove,
    ) -> Result<ThreadState, MessageError> {
        unimplemented!()
    }
    async fn delete_thread(
        &self,
        _: EntityAccessReceipt<MessageWrite>,
        _: Uuid,
        _: Option<String>,
    ) -> Result<ThreadState, MessageError> {
        unimplemented!()
    }
}

/// Open every read route a fragment link can lead to; the answers, and the
/// reads that reached the message service.
async fn open_fragment_link(granted: bool) -> (Vec<(StatusCode, String)>, Vec<&'static str>) {
    let reads = Arc::new(RecordedReads::default());
    let app: Router = router(MessagesRouterState {
        service: reads.clone(),
        access: Arc::new(DocumentAccess { granted }),
        authorization: RoxAuthorizationState::new(Arc::new(SignedIn)),
    });
    let mut answers = Vec::new();
    for path in [
        String::new(),
        "/timeline".into(),
        format!("/items/{MESSAGE}"),
        format!("/threads/{MESSAGE}"),
        "/legacy/7?thread=true".into(),
    ] {
        let request = Request::get(format!("/document/{DOCUMENT}{path}"))
            .header("authorization", "Bearer reader")
            .body(Body::empty())
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        answers.push((status, String::from_utf8(body.to_vec()).unwrap()));
    }
    let reads = reads.0.lock().unwrap().clone();
    (answers, reads)
}

#[tokio::test]
async fn a_fragment_link_shows_nothing_without_access_to_the_document() {
    let (answers, reads) = open_fragment_link(false).await;

    let refused = (
        StatusCode::FORBIDDEN,
        r#"{"message":"forbidden"}"#.to_owned(),
    );
    assert_eq!(answers, vec![refused; 5]);
    assert!(reads.is_empty(), "read without access: {reads:?}");
}

/// The same requests do reach the messages once the document is shared, so the
/// refusal above comes from access and not from a wrong path.
#[tokio::test]
async fn a_fragment_link_reads_the_messages_with_access_to_the_document() {
    let (_, reads) = open_fragment_link(true).await;

    assert_eq!(
        reads,
        [
            "timeline",
            "timeline_entries",
            "get",
            "get_thread",
            "resolve_legacy"
        ]
    );
}

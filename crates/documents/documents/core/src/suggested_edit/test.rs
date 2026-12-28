use super::*;
use crate::permission_token::decode_permission_token;
use crate::ports::editing::MockEditingWorkerService;
use channel_sender::ChannelSender;
use chrono::TimeZone;
use entity_access_core::models::{Entity, EntityPermission, RequiredPermission};
use messages_core::{
    api::{MockMessageCommands, MockMessageReader},
    models::{Message, MessageKind, MessageParent, MessageThread, ThreadState},
};
use model_owner::Owner;
use rox_user_id::user_id::RoxUserIdStr;
use std::sync::{Arc, Mutex};

const DOCUMENT: &str = "019fd3b9-3c6c-7c05-89c2-a27f0121813b";
const USER: &str = "macro|editor@example.com";
const SECRET: &str = "suggested-edit-secret";
const ROOT: Uuid = Uuid::from_u128(1);
const MARK: Uuid = Uuid::from_u128(2);
const ORIGINAL: &str = "ships on Friday";

fn document(file_type: &str) -> DocumentBasic {
    DocumentBasic {
        document_id: DOCUMENT.into(),
        document_name: "Launch plan".into(),
        owner: Owner::from_principal_str("macro|owner@example.com").unwrap(),
        file_type: Some(file_type.into()),
        sub_type: None,
        branched_from_id: None,
        branched_from_version_id: None,
        document_family_id: None,
        project_id: None,
        deleted_at: None,
    }
}

fn receipt<T: RequiredPermission>(document_id: &str) -> EntityAccessReceipt<T> {
    EntityAccessReceipt::try_new_authenticated_user(
        RoxUserIdStr::try_from(USER.to_owned()).unwrap(),
        Entity {
            entity_id: document_id.into(),
            entity_type: EntityType::Document,
        },
        EntityPermission::AccessLevel {
            access_level: AccessLevel::Edit,
        },
    )
    .unwrap()
}

fn at() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 28, 9, 0, 0).unwrap()
}

fn message(id: Uuid) -> Message {
    Message {
        id,
        parent: MessageParent::parse("document", DOCUMENT).unwrap(),
        thread_id: (id != ROOT).then_some(ROOT),
        sender_id: ChannelSender::try_from(USER.to_owned()).unwrap(),
        guest_name: None,
        imported_author: None,
        bot_profile: None,
        mentions: vec![],
        triggered_via: None,
        triggered_by: None,
        content: String::new(),
        created_at: at(),
        updated_at: at(),
        edited_at: None,
        deleted_at: None,
        attachments: vec![],
        reactions: vec![],
        kind: MessageKind::Message,
    }
}

fn thread(anchored: bool, replies: Vec<Message>) -> MessageThread {
    MessageThread {
        state: ThreadState {
            root_id: ROOT,
            user_id: USER.into(),
            resolved: false,
            anchor: anchored.then(|| ThreadAnchor::Markdown {
                mark_id: MARK,
                marked_text: None,
            }),
            created_at: at(),
            updated_at: at(),
            deleted_at: None,
            detached_text: None,
        },
        root: message(ROOT),
        replies,
    }
}

/// A discussion whose replies are live, on text or not.
fn discussion(anchored: bool) -> MockMessageReader {
    let mut reader = MockMessageReader::new();
    reader
        .expect_get_thread()
        .returning(move |_, _| Ok(thread(anchored, vec![])));
    reader.expect_get().returning(|_, id| Ok(message(id)));
    reader
}

fn suggestion(message_id: Uuid, replacement: &str, status: SuggestedEditStatus) -> SuggestedEdit {
    SuggestedEdit {
        message_id,
        thread_id: ROOT,
        original_text: ORIGINAL.into(),
        replacement_text: replacement.into(),
        status,
        decided_by: None,
        decided_at: None,
        created_at: at(),
        claimed_at: None,
    }
}

fn request(replacement: &str) -> SuggestEditRequest<'_> {
    SuggestEditRequest {
        thread_id: ROOT,
        replacement,
        reason: "The date moved.",
    }
}

/// Suggestions in memory, with the accept rules of the real store.
#[derive(Default)]
struct Store(Mutex<Vec<SuggestedEdit>>);

impl Store {
    fn set(
        &self,
        id: Uuid,
        from: &[SuggestedEditStatus],
        to: SuggestedEditStatus,
        by: Option<&str>,
    ) -> Claimed {
        let mut edits = self.0.lock().unwrap();
        let Some(edit) = edits.iter_mut().find(|edit| edit.message_id == id) else {
            return Claimed::Missing;
        };
        if !from.contains(&edit.status) {
            return Claimed::Settled(edit.clone());
        }
        edit.status = to;
        edit.decided_by = by.map(str::to_owned);
        Claimed::Yes(edit.clone())
    }

    fn status(&self, id: Uuid) -> SuggestedEditStatus {
        let edits = self.0.lock().unwrap();
        edits
            .iter()
            .find(|edit| edit.message_id == id)
            .unwrap()
            .status
    }
}

impl SuggestedEditRepo for Store {
    async fn insert(
        &self,
        message_id: Uuid,
        _thread_id: Uuid,
        original_text: &str,
        replacement_text: &str,
    ) -> anyhow::Result<SuggestedEdit> {
        assert_eq!(original_text, ORIGINAL);
        let edit = suggestion(message_id, replacement_text, SuggestedEditStatus::Pending);
        self.0.lock().unwrap().push(edit.clone());
        Ok(edit)
    }

    async fn remove(&self, message_id: Uuid) -> anyhow::Result<()> {
        self.0
            .lock()
            .unwrap()
            .retain(|edit| edit.message_id != message_id);
        Ok(())
    }

    async fn list(&self, _thread_id: Uuid) -> anyhow::Result<Vec<SuggestedEdit>> {
        Ok(self.0.lock().unwrap().clone())
    }

    async fn claim(&self, message_id: Uuid) -> anyhow::Result<Claimed> {
        use SuggestedEditStatus::{Applying, Pending};
        Ok(self.set(message_id, &[Pending, Applying], Applying, None))
    }

    async fn release(&self, claimed: &SuggestedEdit) -> anyhow::Result<()> {
        use SuggestedEditStatus::{Applying, Pending};
        self.set(claimed.message_id, &[Applying], Pending, None);
        Ok(())
    }

    async fn accept(&self, claimed: &SuggestedEdit, by: &str) -> anyhow::Result<Claimed> {
        use SuggestedEditStatus::{Accepted, Applying};
        Ok(self.set(claimed.message_id, &[Applying], Accepted, Some(by)))
    }

    async fn reject(&self, message_id: Uuid, by: &str) -> anyhow::Result<Claimed> {
        use SuggestedEditStatus::{Pending, Rejected};
        Ok(self.set(message_id, &[Pending], Rejected, Some(by)))
    }
}

/// A worker over one marked text, with the replacement rules of the real one.
fn worker(text: &Arc<Mutex<String>>) -> MockEditingWorkerService {
    let mut worker = MockEditingWorkerService::new();
    let text = text.clone();
    worker.expect_replace_marked_text().returning(
        move |document_id, token, mark_id, new, expected, dry_run| {
            assert_eq!((document_id, mark_id), (DOCUMENT, MARK));
            let level = decode_permission_token(token, SECRET).unwrap().access_level;
            assert_eq!(
                level,
                if dry_run {
                    AccessLevel::Comment
                } else {
                    AccessLevel::Edit
                }
            );
            let mut text = text.lock().unwrap();
            let previous_text = text.clone();
            let changed = previous_text != new;
            let answer = if changed && expected.is_some_and(|expected| expected != previous_text) {
                MarkedTextReplacement::Refused(MarkedTextRefusal::Changed)
            } else {
                if !dry_run {
                    *text = new.to_owned();
                }
                MarkedTextReplacement::Replaced {
                    previous_text,
                    changed,
                }
            };
            Box::pin(async move { Ok(answer) })
        },
    );
    worker
}

fn posting() -> MockMessageCommands {
    let mut commands = MockMessageCommands::new();
    commands.expect_post().returning(|_, input| {
        assert_eq!(input.thread_id, Some(ROOT));
        assert_eq!(input.content, "The date moved.");
        Ok(message(
            input.id.expect("the reply has the suggestion's id"),
        ))
    });
    commands
}

struct Host {
    text: Arc<Mutex<String>>,
    worker: MockEditingWorkerService,
    reader: MockMessageReader,
    commands: MockMessageCommands,
    store: Store,
}

impl Host {
    fn new() -> Self {
        let text = Arc::new(Mutex::new(ORIGINAL.to_owned()));
        Self {
            worker: worker(&text),
            text,
            reader: discussion(true),
            commands: posting(),
            store: Store::default(),
        }
    }

    /// Holds one suggestion in the given state.
    fn holding(status: SuggestedEditStatus) -> (Self, Uuid) {
        let host = Self::new();
        let id = Uuid::from_u128(9);
        let edit = suggestion(id, "ships on Monday", status);
        host.store.0.lock().unwrap().push(edit);
        (host, id)
    }

    fn edits(&self) -> SuggestedEdits<'_, MockEditingWorkerService, Store> {
        SuggestedEdits {
            editing: &self.worker,
            messages: &self.reader,
            replies: &self.commands,
            repo: &self.store,
            jwt_secret: SECRET,
        }
    }

    async fn suggest(&self, replacement: &str) -> Result<SuggestedEdit, SuggestedEditError> {
        self.edits()
            .suggest(
                receipt(DOCUMENT),
                receipt(DOCUMENT),
                &document("md"),
                MessageAttribution::ActingUser,
                request(replacement),
            )
            .await
    }

    async fn decide(
        &self,
        id: Uuid,
        decision: SuggestedEditDecision,
    ) -> Result<SuggestedEdit, SuggestedEditError> {
        self.edits()
            .decide(
                receipt(DOCUMENT),
                receipt(DOCUMENT),
                &document("md"),
                id,
                decision,
            )
            .await
    }

    fn text(&self) -> String {
        self.text.lock().unwrap().clone()
    }
}

#[tokio::test]
async fn three_suggestions_for_one_text_wait_and_none_overwrites_the_accepted_one() {
    let host = Host::new();
    let (first, second, third) = tokio::join!(
        host.suggest("ships on Monday"),
        host.suggest("ships in May"),
        host.suggest("is late")
    );
    let (first, second, third) = (first.unwrap(), second.unwrap(), third.unwrap());
    assert_eq!(host.text(), ORIGINAL, "a suggestion changed the document");
    for edit in [&first, &second, &third] {
        assert_eq!(edit.status, SuggestedEditStatus::Pending);
    }

    let accepted = host
        .decide(second.message_id, SuggestedEditDecision::Accept)
        .await
        .unwrap();
    assert_eq!(accepted.status, SuggestedEditStatus::Accepted);
    assert_eq!(accepted.decided_by.as_deref(), Some(USER));
    assert_eq!(host.text(), "ships in May");

    let error = host
        .decide(first.message_id, SuggestedEditDecision::Accept)
        .await
        .unwrap_err();
    assert!(
        matches!(error, SuggestedEditError::TextChanged),
        "{error:?}"
    );
    assert_eq!(host.text(), "ships in May", "the accepted edit was lost");
    assert_eq!(
        host.store.status(first.message_id),
        SuggestedEditStatus::Pending
    );

    let rejected = host
        .decide(third.message_id, SuggestedEditDecision::Reject)
        .await
        .unwrap();
    assert_eq!(rejected.status, SuggestedEditStatus::Rejected);
    assert_eq!(host.text(), "ships in May");
}

#[tokio::test]
async fn a_repeated_decision_succeeds_and_the_opposite_one_is_refused() {
    use SuggestedEditDecision::{Accept, Reject};
    for (status, same, opposite) in [
        (SuggestedEditStatus::Accepted, Accept, Reject),
        (SuggestedEditStatus::Rejected, Reject, Accept),
    ] {
        let (host, id) = Host::holding(status);
        assert_eq!(host.decide(id, same).await.unwrap().status, status);
        let error = host.decide(id, opposite).await.unwrap_err();
        assert!(
            matches!(&error, SuggestedEditError::Settled(edit) if edit.status == status),
            "{error:?}"
        );
        assert_eq!(host.text(), ORIGINAL);
    }
}

#[tokio::test]
async fn an_accept_interrupted_after_the_write_is_finished_by_accepting_again() {
    let (mut host, id) = Host::holding(SuggestedEditStatus::Pending);
    let mut lost = MockEditingWorkerService::new();
    lost.expect_replace_marked_text()
        .returning(|_, _, _, _, _, _| Box::pin(async { anyhow::bail!("connection reset") }));
    let working = std::mem::replace(&mut host.worker, lost);
    // The worker wrote the text, and its answer was lost.
    *host.text.lock().unwrap() = "ships on Monday".into();

    let error = host
        .decide(id, SuggestedEditDecision::Accept)
        .await
        .unwrap_err();
    assert!(matches!(error, SuggestedEditError::Editing(_)), "{error:?}");
    assert_eq!(host.store.status(id), SuggestedEditStatus::Applying);

    host.worker = working;
    let accepted = host
        .decide(id, SuggestedEditDecision::Accept)
        .await
        .unwrap();
    assert_eq!(accepted.status, SuggestedEditStatus::Accepted);
    assert_eq!(host.text(), "ships on Monday");
}

#[tokio::test]
async fn accepting_after_the_text_was_deleted_leaves_the_suggestion_waiting() {
    let (mut host, id) = Host::holding(SuggestedEditStatus::Pending);
    host.reader = discussion(false);
    let error = host
        .decide(id, SuggestedEditDecision::Accept)
        .await
        .unwrap_err();
    assert!(matches!(error, SuggestedEditError::TextGone), "{error:?}");
    assert_eq!(host.store.status(id), SuggestedEditStatus::Pending);
}

#[tokio::test]
async fn a_suggestion_outside_the_document_is_not_found() {
    let (mut host, id) = Host::holding(SuggestedEditStatus::Pending);
    let mut reader = MockMessageReader::new();
    reader
        .expect_get()
        .returning(|_, _| Err(MessageError::NotFound));
    host.reader = reader;
    let error = host
        .decide(id, SuggestedEditDecision::Accept)
        .await
        .unwrap_err();
    assert!(
        matches!(error, SuggestedEditError::Message(MessageError::NotFound)),
        "{error:?}"
    );
    assert_eq!(host.text(), ORIGINAL);
}

#[tokio::test]
async fn a_suggestion_whose_reply_cannot_be_posted_is_dropped() {
    let mut host = Host::new();
    let mut commands = MockMessageCommands::new();
    commands
        .expect_post()
        .returning(|_, _| Err(MessageError::Forbidden));
    host.commands = commands;
    let error = host.suggest("ships on Monday").await.unwrap_err();
    assert!(
        matches!(error, SuggestedEditError::Message(MessageError::Forbidden)),
        "{error:?}"
    );
    assert!(host.store.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn suggestions_that_cannot_be_applied_are_refused_before_anything_is_kept() {
    let host = Host::new();
    // Two units each, as the editing worker counts them.
    let too_long = "😀".repeat(REPLACEMENT_LIMIT / 2 + 1);
    for replacement in ["", "  ", "two\nlines", too_long.as_str(), ORIGINAL] {
        let error = host.suggest(replacement).await.unwrap_err();
        assert!(matches!(error, SuggestedEditError::Invalid(_)), "{error:?}");
    }
    let mut unanchored = Host::new();
    unanchored.reader = discussion(false);
    let error = unanchored.suggest("ships on Monday").await.unwrap_err();
    assert!(matches!(error, SuggestedEditError::Invalid(_)), "{error:?}");

    for (id, file_type) in [
        ("019fd3b9-3c6c-7c05-89c2-a27f01218100", "md"),
        (DOCUMENT, "pdf"),
    ] {
        host.edits()
            .suggest(
                receipt(id),
                receipt(DOCUMENT),
                &document(file_type),
                MessageAttribution::ActingUser,
                request("ships on Monday"),
            )
            .await
            .unwrap_err();
    }
    assert!(host.store.0.lock().unwrap().is_empty());
    assert!(unanchored.store.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn suggestions_on_deleted_replies_are_not_listed() {
    let (mut host, live) = Host::holding(SuggestedEditStatus::Pending);
    let deleted = Uuid::from_u128(10);
    let edit = suggestion(deleted, "is late", SuggestedEditStatus::Pending);
    host.store.0.lock().unwrap().push(edit);
    let mut reader = MockMessageReader::new();
    reader.expect_get_thread().returning(move |_, _| {
        let mut gone = message(deleted);
        gone.deleted_at = Some(at());
        Ok(thread(true, vec![message(live), gone]))
    });
    host.reader = reader;
    let listed = host.edits().list(receipt(DOCUMENT), ROOT).await.unwrap();
    let ids: Vec<_> = listed.iter().map(|edit| edit.message_id).collect();
    assert_eq!(ids, [live]);
}

#[tokio::test]
async fn a_full_discussion_takes_another_suggestion_once_a_reply_is_deleted() {
    let ids: Vec<_> = (0..WAITING_LIMIT)
        .map(|n| Uuid::from_u128(100 + n as u128))
        .collect();
    for (deleted, accepted) in [(false, false), (true, true)] {
        let mut host = Host::new();
        *host.store.0.lock().unwrap() = ids
            .iter()
            .map(|id| suggestion(*id, "is late", SuggestedEditStatus::Pending))
            .collect();
        let mut replies: Vec<_> = ids.iter().map(|id| message(*id)).collect();
        replies[0].deleted_at = deleted.then(at);
        let mut reader = MockMessageReader::new();
        reader
            .expect_get_thread()
            .returning(move |_, _| Ok(thread(true, replies.clone())));
        host.reader = reader;
        let suggested = host.suggest("ships on Monday").await;
        assert_eq!(suggested.is_ok(), accepted, "{suggested:?}");
    }
}

//! Reads through approved requests, over real tasks, documents and mail.
use super::*;
use crate::{
    contents::{LiveMarkdown, PgObjectContents},
    tasks::PgAgentTasks,
};
use agent_object_access_core::contents::Opened;
use std::sync::Mutex;
use uuid::uuid;

const DOCUMENT: Uuid = uuid!("d1000000-0000-0000-0000-000000000001");
const TASK: Uuid = uuid!("d1000000-0000-0000-0000-000000000002");
const CLOSED_TASK: Uuid = uuid!("d1000000-0000-0000-0000-000000000003");
const ANOTHERS_TASK: Uuid = uuid!("d1000000-0000-0000-0000-000000000004");
const INVOICE: Uuid = uuid!("d1000000-0000-0000-0000-000000000005");
const STRANGERS: Uuid = uuid!("d1000000-0000-0000-0000-000000000006");
const PICTURE: Uuid = uuid!("d1000000-0000-0000-0000-000000000007");
const MESSAGE: Uuid = uuid!("f1000000-0000-0000-0000-000000000001");
const SAVED_ATTACHMENT: &str = "b1000000-0000-0000-0000-000000000001";
const OTHER_ATTACHMENT: &str = "b1000000-0000-0000-0000-000000000002";

struct Text(Mutex<String>);

impl LiveMarkdown for Text {
    async fn markdown(&self, _: &str) -> Result<String, AccessError> {
        Ok(self.0.lock().unwrap().clone())
    }
}

struct Reads {
    pool: PgPool,
    fixture: Fixture,
    contents: PgObjectContents<Text>,
    tasks: PgAgentTasks,
}

/// For an agent whose person lets it only know that objects exist.
async fn reads(pool: PgPool) -> Reads {
    let reads = reads_without_levels(pool).await;
    for kind in [ObjectKind::Document, ObjectKind::EmailMessage] {
        let discover = AccessLevel::Discover;
        reads.fixture.lower(kind, discover, false).await;
    }
    reads
}

/// For an agent nobody set a level for, as every agent starts.
async fn reads_without_levels(pool: PgPool) -> Reads {
    person(&pool, "stranger@example.test").await;
    let fixture = fixture(pool.clone()).await;
    sqlx::raw_sql(include_str!("read_requested/seed.sql"))
        .execute(&pool)
        .await
        .unwrap();
    Reads {
        contents: PgObjectContents {
            pool: pool.clone(),
            live: Text(Mutex::new("secret plan: caf\u{e9} at nine".into())),
        },
        tasks: PgAgentTasks { pool: pool.clone() },
        pool,
        fixture,
    }
}

fn object(kind: ObjectKind, id: Uuid) -> ObjectRef {
    ObjectRef {
        kind,
        id: id.to_string(),
    }
}

fn range(start: u32, end: u32) -> Option<FragmentSelector> {
    Some(FragmentSelector::Document {
        range: CharRange { start, end },
    })
}

fn attachment(id: &str) -> Option<FragmentSelector> {
    Some(FragmentSelector::Email {
        part: EmailPart::Attachment,
        attachment_id: Some(id.into()),
    })
}

impl Reads {
    fn ask(
        &self,
        object: ObjectRef,
        level: AccessLevel,
        fragment: Option<FragmentSelector>,
    ) -> NewAccessRequest {
        NewAccessRequest {
            fragment,
            external_model: true,
            ..self.fixture.ask(&object, TASK, level)
        }
    }

    async fn request(&self, new: NewAccessRequest) -> Result<AccessRequest, AccessError> {
        let access = &self.fixture.access;
        access.request(new, &self.contents, &self.tasks).await
    }

    async fn approved(&self, new: NewAccessRequest) -> Uuid {
        let request = self.request(new).await.unwrap().id;
        let approve = Answer::Approve { expires_at: None };
        let owner = &self.fixture.owner;
        let access = &self.fixture.access;
        access.answer(owner, request, approve).await.unwrap();
        request
    }

    async fn read(&self, request: Uuid, task: Uuid) -> Result<Opened, AccessError> {
        self.fixture
            .access
            .read_requested(
                &self.fixture.agent,
                request,
                task,
                &self.contents,
                &self.tasks,
            )
            .await
            .map(|(_, opened)| opened)
    }

    async fn reads(&self, new: NewAccessRequest) -> Result<Opened, AccessError> {
        let request = self.approved(new).await;
        self.read(request, TASK).await
    }
}

fn text(text: &str) -> Result<Opened, AccessError> {
    Ok(Opened::Text(text.into()))
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_approved_range_opens_only_itself_and_only_for_its_task(pool: PgPool) {
    let reads = reads(pool).await;
    let document = object(ObjectKind::Document, DOCUMENT);
    let ask = reads.ask(document.clone(), AccessLevel::ReadFragment, range(13, 17));
    let request = reads.request(ask).await.unwrap().id;
    assert_eq!(reads.read(request, TASK).await, Err(AccessError::Conflict));

    let approve = Answer::Approve { expires_at: None };
    let access = &reads.fixture.access;
    let owner = &reads.fixture.owner;
    access.answer(owner, request, approve).await.unwrap();
    assert_eq!(reads.read(request, TASK).await, text("caf\u{e9}"));

    for task in [CLOSED_TASK, ANOTHERS_TASK, Uuid::now_v7()] {
        assert_eq!(
            reads.read(request, task).await,
            Err(AccessError::Refused(DenyReason::OutsideTask))
        );
    }
    let denials = access.denials(owner, 10).await.unwrap();
    assert_eq!(denials.len(), 3);
    assert!(denials.iter().all(|denial| denial.object == document));

    // Another agent's request is not there at all.
    let stranger = user("macro|stranger@example.test".into()).unwrap();
    assert_eq!(
        access
            .read_requested(&stranger, request, TASK, &reads.contents, &reads.tasks)
            .await
            .unwrap_err(),
        AccessError::NotFound
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_approval_ends_with_its_task_and_with_a_revoked_grant(pool: PgPool) {
    let reads = reads(pool).await;
    let document = object(ObjectKind::Document, DOCUMENT);
    let ask = reads.ask(document, AccessLevel::ReadContent, None);
    let request = reads.approved(ask).await;
    assert_eq!(
        reads.read(request, TASK).await,
        text("secret plan: caf\u{e9} at nine")
    );

    let complete = |entity: Uuid| {
        sqlx::query!(
            r#"UPDATE entity_properties SET entity_id = $1
               WHERE entity_id = $2 AND property_definition_id = $3"#,
            entity.to_string(),
            if entity == TASK { CLOSED_TASK } else { TASK }.to_string(),
            uuid!("00000001-0000-0000-0000-000000000002"),
        )
        .execute(&reads.pool)
    };
    complete(TASK).await.unwrap();
    let outside = Err(AccessError::Refused(DenyReason::OutsideTask));
    assert_eq!(reads.read(request, TASK).await, outside);
    complete(CLOSED_TASK).await.unwrap();
    assert!(reads.read(request, TASK).await.is_ok());

    let owner = &reads.fixture.owner;
    let access = &reads.fixture.access;
    let grants = access.grants(owner).await.unwrap();
    assert_eq!(grants.len(), 1);
    assert!(access.revoke(owner, grants[0].id).await.unwrap());
    assert!(access.grants(owner).await.unwrap().is_empty());
    assert_eq!(
        reads.read(request, TASK).await,
        Err(AccessError::Refused(DenyReason::BelowLevel))
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn without_levels_only_the_approval_opens_an_object(pool: PgPool) {
    let reads = reads_without_levels(pool).await;
    let owner = &reads.fixture.owner;
    let access = &reads.fixture.access;
    let document = object(ObjectKind::Document, DOCUMENT);
    let content = || reads.ask(document.clone(), AccessLevel::ReadContent, None);

    let mut ask = content();
    ask.external_model = false;
    let request = reads.approved(ask).await;
    assert_eq!(
        reads.read(request, TASK).await,
        Err(AccessError::Refused(DenyReason::ExternalModel))
    );

    let request = reads.approved(content()).await;
    let opened = text("secret plan: caf\u{e9} at nine");
    assert_eq!(reads.read(request, TASK).await, opened);
    assert_eq!(
        reads.read(request, CLOSED_TASK).await,
        Err(AccessError::Refused(DenyReason::OutsideTask))
    );

    for grant in access.grants(owner).await.unwrap() {
        assert!(access.revoke(owner, grant.id).await.unwrap());
    }
    assert_eq!(
        reads.read(request, TASK).await,
        Err(AccessError::Refused(DenyReason::BelowLevel))
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn content_not_approved_for_an_external_model_is_refused(pool: PgPool) {
    let reads = reads(pool).await;
    let document = object(ObjectKind::Document, DOCUMENT);
    for (level, fragment) in [
        (AccessLevel::ReadContent, None),
        (AccessLevel::ReadFragment, range(0, 4)),
    ] {
        let mut ask = reads.ask(document.clone(), level, fragment);
        ask.external_model = false;
        let request = reads.approved(ask).await;
        assert_eq!(
            reads.read(request, TASK).await,
            Err(AccessError::Refused(DenyReason::ExternalModel))
        );
    }
    // Nothing of the content leaves with the properties, so they need no
    // such permission.
    let mut ask = reads.ask(document, AccessLevel::ReadMetadata, None);
    ask.external_model = false;
    let opened = reads.reads(ask).await.unwrap();
    assert!(matches!(opened, Opened::Metadata(metadata) if metadata.updated_at.is_some()));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_edit_moves_no_other_text_under_an_approved_range(pool: PgPool) {
    let reads = reads(pool).await;
    let document = object(ObjectKind::Document, DOCUMENT);
    let ask = reads.ask(document, AccessLevel::ReadFragment, range(0, 11));
    let request = reads.approved(ask).await;

    *reads.contents.live.0.lock().unwrap() = "secret plan, rewritten after it".into();
    assert_eq!(reads.read(request, TASK).await, text("secret plan"));
    *reads.contents.live.0.lock().unwrap() = "another text altogether".into();
    assert_eq!(reads.read(request, TASK).await, Err(AccessError::Changed));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn mail_opens_by_its_parts(pool: PgPool) {
    let reads = reads(pool).await;
    let message = || object(ObjectKind::EmailMessage, MESSAGE);
    let ask = |level, fragment| reads.ask(message(), level, fragment);

    let exists = reads.reads(ask(AccessLevel::Discover, None)).await;
    assert_eq!(exists, Ok(Opened::Exists));
    let metadata = ObjectMetadata {
        date: "2026-01-02T03:04:05Z".parse().ok(),
        labels: Some(vec!["Invoices".into()]),
        has_attachments: Some(true),
        updated_at: None,
    };
    assert_eq!(
        reads.reads(ask(AccessLevel::ReadMetadata, None)).await,
        Ok(Opened::Metadata(metadata))
    );
    let fragment = AccessLevel::ReadFragment;
    assert_eq!(
        reads.reads(ask(fragment, Some(body()))).await,
        text("The body only")
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_attachment_opens_once_it_was_saved_as_a_document_with_text(pool: PgPool) {
    let reads = reads(pool).await;
    let message = || object(ObjectKind::EmailMessage, MESSAGE);
    let fragment = AccessLevel::ReadFragment;
    for (id, expected) in [
        (SAVED_ATTACHMENT, text("Total: 40")),
        (OTHER_ATTACHMENT, Err(AccessError::NoText)),
        ("not-an-attachment", Err(AccessError::NotFound)),
    ] {
        let ask = reads.ask(message(), fragment, attachment(id));
        let request = reads.approved(ask).await;
        assert_eq!(reads.read(request, TASK).await, expected, "{id}");
        // Only one open or live ask per object, level and task matters here.
        sqlx::query!("UPDATE agent_object_access_grants SET revoked_at = now()")
            .execute(&reads.pool)
            .await
            .unwrap();
    }
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn asking_tells_nothing_about_objects_the_agent_may_not_know_of(pool: PgPool) {
    let reads = reads(pool).await;
    let content = AccessLevel::ReadContent;
    let document = |id| object(ObjectKind::Document, id);
    // Someone else's, missing, a task, and not even an id.
    let mut not_found = vec![
        document(STRANGERS),
        document(Uuid::now_v7()),
        document(TASK),
    ];
    not_found.push(object(ObjectKind::EmailMessage, DOCUMENT));
    not_found.push(ObjectRef {
        kind: ObjectKind::EmailMessage,
        id: "message".into(),
    });
    for object in not_found {
        let asked = reads.request(reads.ask(object, content, None)).await;
        assert_eq!(asked.unwrap_err(), AccessError::NotFound);
    }
    let kind = ObjectKind::Document;
    reads.fixture.lower(kind, AccessLevel::Hidden, false).await;
    let hidden = reads.ask(document(DOCUMENT), content, None);
    let asked = reads.request(hidden).await;
    assert_eq!(asked.unwrap_err(), AccessError::NotFound);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_hidden_message_stays_hidden_however_its_id_is_spelled(pool: PgPool) {
    let reads = reads(pool).await;
    let message = object(ObjectKind::EmailMessage, MESSAGE);
    let (agent, owner) = (&reads.fixture.agent, &reads.fixture.owner);
    let access = &reads.fixture.access;
    access
        .set_standing(
            agent.clone(),
            owner.clone(),
            message.clone(),
            AccessLevel::Hidden,
            None,
            false,
            None,
        )
        .await
        .unwrap();
    for id in [
        MESSAGE.to_string().to_uppercase(),
        MESSAGE.simple().to_string(),
    ] {
        let kind = ObjectKind::EmailMessage;
        let ask = reads.ask(ObjectRef { kind, id }, AccessLevel::ReadContent, None);
        assert_eq!(reads.request(ask).await.unwrap_err(), AccessError::NotFound);
    }
    // What the person's log names is the message as stored.
    let denials = access.denials(owner, 10).await.unwrap();
    assert!(!denials.is_empty());
    assert!(denials.iter().all(|denial| denial.object == message));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_strangers_or_deleted_copy_never_stands_in_for_an_attachment(pool: PgPool) {
    let reads = reads(pool).await;
    sqlx::query!(
        "INSERT INTO document_email (document_id, email_attachment_id) VALUES ($1, $2)",
        STRANGERS.to_string(),
        uuid!("b1000000-0000-0000-0000-000000000002"),
    )
    .execute(&reads.pool)
    .await
    .unwrap();
    let message = object(ObjectKind::EmailMessage, MESSAGE);
    let ask = reads.ask(
        message,
        AccessLevel::ReadFragment,
        attachment(OTHER_ATTACHMENT),
    );
    let request = reads.approved(ask).await;
    assert_eq!(reads.read(request, TASK).await, Err(AccessError::NoText));
    sqlx::query!(
        "INSERT INTO document_email (document_id, email_attachment_id) VALUES ($1, $2)",
        INVOICE.to_string(),
        uuid!("b1000000-0000-0000-0000-000000000002"),
    )
    .execute(&reads.pool)
    .await
    .unwrap();
    assert_eq!(reads.read(request, TASK).await, text("Total: 40"));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_agent_asks_only_for_its_own_open_task(pool: PgPool) {
    let reads = reads(pool).await;
    for task in [CLOSED_TASK, ANOTHERS_TASK, DOCUMENT, Uuid::now_v7()] {
        let document = object(ObjectKind::Document, DOCUMENT);
        let mut ask = reads.ask(document, AccessLevel::ReadContent, None);
        ask.task = task;
        let asked = reads.request(ask).await;
        assert!(matches!(asked, Err(AccessError::Invalid(_))), "{task}");
    }
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_document_reads_as_its_kind_of_text(pool: PgPool) {
    let reads = reads(pool).await;
    let document = |id| object(ObjectKind::Document, id);
    let content = |id| reads.ask(document(id), AccessLevel::ReadContent, None);
    assert_eq!(reads.reads(content(INVOICE)).await, text("Total: 40"));
    assert_eq!(
        reads.reads(content(PICTURE)).await,
        Err(AccessError::NoText)
    );
    let part = reads.ask(document(PICTURE), AccessLevel::ReadFragment, range(0, 4));
    assert_eq!(reads.request(part).await.unwrap_err(), AccessError::NoText);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_person_sees_the_levels_they_set(pool: PgPool) {
    let fixture = fixture(pool).await;
    let mail = ObjectKind::EmailMessage;
    fixture.lower(mail, AccessLevel::ReadMetadata, false).await;
    let kind = ObjectKind::Document;
    fixture.lower(kind, AccessLevel::ReadContent, true).await;
    let default = |kind, level, external_model| AgentDefault {
        agent: fixture.agent.clone(),
        owner: fixture.owner.clone(),
        kind,
        level,
        external_model,
    };
    assert_eq!(
        fixture.access.defaults(&fixture.owner).await.unwrap(),
        [
            default(kind, AccessLevel::ReadContent, true),
            default(mail, AccessLevel::ReadMetadata, false),
        ]
    );
    assert_eq!(fixture.access.defaults(&fixture.agent).await, Ok(vec![]));
}

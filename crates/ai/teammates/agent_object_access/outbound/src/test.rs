//! Live-database regressions: defaults, the request → approve → read flow,
//! task scoping, the external model flag and the denial log.
use super::*;
use agent_object_access_core::{
    contents::{AgentTasks, ObjectContents, ObjectMetadata},
    models::{CharRange, Decision, EmailPart, Need},
    service::{AgentObjectAccess, NewAccessRequest},
};
use rox_db_migrator::ROX_DB_MIGRATIONS;

mod read_requested;

async fn person(pool: &PgPool, email: &str) -> RoxUserIdStr<'static> {
    let account = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO rox_user(id,username,email,stripe_customer_id) VALUES($1,$2,$2,$3)",
        account,
        email,
        format!("fixture-{account}")
    )
    .execute(pool)
    .await
    .expect("account");
    let id = format!("macro|{email}");
    sqlx::query!(
        r#"INSERT INTO "User"(id,email,rox_user_id) VALUES($1,$2,$3)"#,
        id,
        email,
        account
    )
    .execute(pool)
    .await
    .expect("user");
    user(id).expect("fixture")
}

/// Every object is the owner's and has text; every task is the agent's.
struct Anything;

#[async_trait]
impl ObjectContents for Anything {
    async fn metadata(
        &self,
        _: &RoxUserIdStr<'_>,
        _: &ObjectRef,
    ) -> Result<Option<ObjectMetadata>, AccessError> {
        Ok(Some(ObjectMetadata::default()))
    }

    async fn text(
        &self,
        _: &RoxUserIdStr<'_>,
        _: &ObjectRef,
    ) -> Result<Option<String>, AccessError> {
        Ok(Some("text".into()))
    }

    async fn attachment_text(
        &self,
        _: &RoxUserIdStr<'_>,
        _: &ObjectRef,
        _: &str,
    ) -> Result<Option<String>, AccessError> {
        Ok(Some("text".into()))
    }
}

#[async_trait]
impl AgentTasks for Anything {
    async fn works_on(&self, _: &RoxUserIdStr<'_>, _: Uuid) -> Result<bool, AccessError> {
        Ok(true)
    }
}

struct Fixture {
    access: AgentObjectAccess<PgAccessRepository>,
    agent: RoxUserIdStr<'static>,
    owner: RoxUserIdStr<'static>,
}

async fn fixture(pool: PgPool) -> Fixture {
    let agent = person(&pool, "agent@example.test").await;
    let owner = person(&pool, "owner@example.test").await;
    Fixture {
        access: AgentObjectAccess::new(PgAccessRepository::new(pool)),
        agent,
        owner,
    }
}

fn email() -> ObjectRef {
    ObjectRef {
        kind: ObjectKind::EmailMessage,
        id: Uuid::now_v7().to_string(),
    }
}

fn body() -> FragmentSelector {
    FragmentSelector::Email {
        part: EmailPart::Body,
        attachment_id: None,
    }
}

impl Fixture {
    async fn check(&self, object: &ObjectRef, task: Option<Uuid>, need: Need) -> Decision {
        self.access
            .check(&self.agent, &self.owner, object, task, &need)
            .await
            .expect("check")
    }

    async fn lower(&self, kind: ObjectKind, level: AccessLevel, external_model: bool) {
        self.access
            .set_default(&AgentDefault {
                agent: self.agent.clone(),
                owner: self.owner.clone(),
                kind,
                level,
                external_model,
            })
            .await
            .expect("default");
    }

    fn ask(&self, object: &ObjectRef, task: Uuid, level: AccessLevel) -> NewAccessRequest {
        NewAccessRequest {
            agent: self.agent.clone(),
            owner: self.owner.clone(),
            object: object.clone(),
            level,
            fragment: (level == AccessLevel::ReadFragment).then(body),
            external_model: false,
            task,
            reason: "Quote the invoice total in the project report".into(),
        }
    }
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn existing_agents_keep_their_access_until_lowered(pool: PgPool) {
    let fixture = fixture(pool).await;
    let message = email();
    let document = ObjectRef {
        kind: ObjectKind::Document,
        id: Uuid::now_v7().to_string(),
    };
    for object in [&message, &document] {
        assert_eq!(
            fixture.check(object, None, Need::ReadContent).await,
            Decision::Allow
        );
        assert_eq!(
            fixture.check(object, None, Need::ExternalModel(None)).await,
            Decision::Allow
        );
    }

    fixture
        .lower(ObjectKind::EmailMessage, AccessLevel::Discover, false)
        .await;
    assert_eq!(
        fixture.check(&message, None, Need::Discover).await,
        Decision::Allow
    );
    for need in [
        Need::ReadMetadata,
        Need::ReadFragment(body()),
        Need::ReadContent,
    ] {
        assert_eq!(
            fixture.check(&message, None, need).await,
            Decision::Deny(DenyReason::BelowLevel)
        );
    }
    // Lowering email leaves documents alone.
    assert_eq!(
        fixture.check(&document, None, Need::ReadContent).await,
        Decision::Allow
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn approved_fragment_reads_only_within_its_task(pool: PgPool) {
    let fixture = fixture(pool).await;
    fixture
        .lower(ObjectKind::EmailMessage, AccessLevel::Discover, false)
        .await;
    let message = email();
    let task = Uuid::now_v7();

    let request = fixture
        .access
        .request(
            fixture.ask(&message, task, AccessLevel::ReadFragment),
            &Anything,
            &Anything,
        )
        .await
        .expect("request");
    assert_eq!(
        fixture
            .access
            .request(
                fixture.ask(&message, task, AccessLevel::ReadFragment),
                &Anything,
                &Anything,
            )
            .await
            .unwrap_err(),
        AccessError::Conflict
    );
    let open = fixture
        .access
        .open_requests(&fixture.owner, 10)
        .await
        .expect("open");
    assert_eq!(
        open.iter().map(|open| open.id).collect::<Vec<_>>(),
        vec![request.id]
    );
    assert_eq!(open[0].fragment, Some(body()));
    // Nothing is granted before the answer.
    assert_eq!(
        fixture
            .check(&message, Some(task), Need::ReadFragment(body()))
            .await,
        Decision::Deny(DenyReason::BelowLevel)
    );

    // Only the person asked may answer.
    assert_eq!(
        fixture
            .access
            .answer(
                &fixture.agent,
                request.id,
                Answer::Approve { expires_at: None }
            )
            .await
            .unwrap_err(),
        AccessError::NotFound
    );
    let answered = fixture
        .access
        .answer(
            &fixture.owner,
            request.id,
            Answer::Approve { expires_at: None },
        )
        .await
        .expect("approve");
    assert_eq!(answered.status, RequestStatus::Approved);
    assert_eq!(
        fixture
            .access
            .answer(&fixture.owner, request.id, Answer::Deny)
            .await
            .unwrap_err(),
        AccessError::Conflict
    );

    assert_eq!(
        fixture
            .check(&message, Some(task), Need::ReadFragment(body()))
            .await,
        Decision::Allow
    );
    assert_eq!(
        fixture.check(&message, Some(task), Need::ReadContent).await,
        Decision::Deny(DenyReason::BelowLevel)
    );
    assert_eq!(
        fixture
            .check(&message, Some(Uuid::now_v7()), Need::ReadFragment(body()))
            .await,
        Decision::Deny(DenyReason::OutsideTask)
    );
    assert_eq!(
        fixture
            .check(&message, Some(task), Need::ExternalModel(Some(body())))
            .await,
        Decision::Deny(DenyReason::ExternalModel)
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn denials_are_logged_without_content(pool: PgPool) {
    let fixture = fixture(pool).await;
    fixture
        .lower(ObjectKind::Document, AccessLevel::ReadMetadata, false)
        .await;
    let document = ObjectRef {
        kind: ObjectKind::Document,
        id: Uuid::now_v7().to_string(),
    };
    let task = Uuid::now_v7();
    let range = FragmentSelector::Document {
        range: CharRange { start: 0, end: 40 },
    };
    assert_eq!(
        fixture
            .check(&document, Some(task), Need::ReadFragment(range))
            .await,
        Decision::Deny(DenyReason::BelowLevel)
    );
    assert_eq!(
        fixture.check(&document, None, Need::ReadMetadata).await,
        Decision::Allow
    );

    let denials = fixture
        .access
        .denials(&fixture.owner, 10)
        .await
        .expect("denials");
    assert_eq!(denials.len(), 1);
    let denial = &denials[0];
    assert_eq!(denial.agent, fixture.agent);
    assert_eq!(denial.object, document);
    assert_eq!(denial.need, "read_fragment");
    assert_eq!(denial.reason, DenyReason::BelowLevel);
    assert_eq!(denial.task, Some(task));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn standing_level_replaces_the_default_and_revokes(pool: PgPool) {
    let fixture = fixture(pool).await;
    let message = email();
    let lowered = fixture
        .access
        .set_standing(
            fixture.agent.clone(),
            fixture.owner.clone(),
            message.clone(),
            AccessLevel::Hidden,
            None,
            false,
            None,
        )
        .await
        .expect("standing");
    assert_eq!(
        fixture.check(&message, None, Need::Discover).await,
        Decision::Deny(DenyReason::BelowLevel)
    );
    // A second standing level replaces the first.
    let raised = fixture
        .access
        .set_standing(
            fixture.agent.clone(),
            fixture.owner.clone(),
            message.clone(),
            AccessLevel::ReadMetadata,
            None,
            false,
            None,
        )
        .await
        .expect("standing");
    assert_eq!(
        fixture.check(&message, None, Need::ReadMetadata).await,
        Decision::Allow
    );
    assert!(
        !fixture
            .access
            .revoke(&fixture.owner, lowered.id)
            .await
            .expect("revoke")
    );
    assert!(
        fixture
            .access
            .revoke(&fixture.owner, raised.id)
            .await
            .expect("revoke")
    );
    // Back to the agent's default: unchanged behaviour.
    assert_eq!(
        fixture.check(&message, None, Need::ReadContent).await,
        Decision::Allow
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn another_persons_grant_on_the_same_id_counts_for_nothing(pool: PgPool) {
    let stranger = person(&pool, "stranger@example.test").await;
    let fixture = fixture(pool).await;
    fixture
        .lower(ObjectKind::EmailMessage, AccessLevel::Hidden, false)
        .await;
    let message = email();
    fixture
        .access
        .set_standing(
            fixture.agent.clone(),
            stranger,
            message.clone(),
            AccessLevel::ReadContent,
            None,
            true,
            None,
        )
        .await
        .expect("standing");
    assert_eq!(
        fixture.check(&message, None, Need::Discover).await,
        Decision::Deny(DenyReason::BelowLevel)
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn rejected_changes_keep_the_restriction(pool: PgPool) {
    let fixture = fixture(pool).await;
    let message = email();
    fixture
        .access
        .set_standing(
            fixture.agent.clone(),
            fixture.owner.clone(),
            message.clone(),
            AccessLevel::Hidden,
            None,
            false,
            None,
        )
        .await
        .expect("standing");
    let past = Utc::now() - chrono::TimeDelta::minutes(1);
    assert!(matches!(
        fixture
            .access
            .set_standing(
                fixture.agent.clone(),
                fixture.owner.clone(),
                message.clone(),
                AccessLevel::ReadContent,
                None,
                true,
                Some(past),
            )
            .await,
        Err(AccessError::Invalid(_))
    ));
    assert_eq!(
        fixture.check(&message, None, Need::ReadContent).await,
        Decision::Deny(DenyReason::BelowLevel)
    );
    // A selector that does not fit the object is refused, not decided.
    let range = FragmentSelector::Document {
        range: CharRange { start: 5, end: 1 },
    };
    assert!(matches!(
        fixture
            .access
            .check(
                &fixture.agent,
                &fixture.owner,
                &message,
                None,
                &Need::ReadFragment(range),
            )
            .await,
        Err(AccessError::Invalid(_))
    ));
}

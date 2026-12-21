#![cfg_attr(not(test), allow(dead_code, unused_imports))]
use std::sync::Mutex;

use chrono::{TimeZone, Utc};
use entity_access_core::models::{AccessError, EntityAccessReceipt, EntityType, ViewAccessLevel};

use crate::model::LegacySkillDocument;

pub use skill_sets::FakeSkillSets;

mod skill_sets;

use super::*;

/// A registry holding `skills`, with Drive documents waiting to be imported.
#[derive(Clone, Default)]
pub struct FakeCatalog {
    skills: Arc<Mutex<Vec<(SkillSummary, String)>>>,
    legacy: Arc<Mutex<Vec<LegacySkillDocument>>>,
    failing: bool,
}

impl FakeCatalog {
    /// A registry listing `skills`, each with the body `# <name>`.
    pub fn returning(skills: Vec<SkillSummary>) -> Self {
        Self {
            skills: Arc::new(Mutex::new(
                skills
                    .into_iter()
                    .map(|skill| {
                        let body = format!("# {}\n", skill.name);
                        (skill, body)
                    })
                    .collect(),
            )),
            ..Self::default()
        }
    }

    /// A registry whose every call fails.
    pub fn failing() -> Self {
        Self {
            failing: true,
            ..Self::default()
        }
    }

    /// Give the user a Drive skill document to import.
    #[must_use]
    pub fn with_legacy(self, document: LegacySkillDocument) -> Self {
        self.legacy.lock().unwrap().push(document);
        self
    }

    fn check(&self) -> Result<(), SkillError> {
        if self.failing {
            return Err(SkillError::ListFailed(anyhow::anyhow!("registry down")));
        }
        Ok(())
    }
}

impl SkillCatalog for FakeCatalog {
    async fn list_skills(
        &self,
        user_id: &RoxUserIdStr<'_>,
        limit: u16,
    ) -> Result<Vec<SkillSummary>, SkillError> {
        assert_eq!(user_id, &user());
        self.check()?;
        Ok(self
            .skills
            .lock()
            .unwrap()
            .iter()
            .take(usize::from(limit))
            .map(|(skill, _)| skill.clone())
            .collect())
    }

    async fn read_skill(
        &self,
        _user_id: &RoxUserIdStr<'_>,
        skill_id: uuid::Uuid,
    ) -> Result<Option<SkillContent>, SkillError> {
        self.check()?;
        Ok(self
            .skills
            .lock()
            .unwrap()
            .iter()
            .find(|(skill, _)| skill.document_id == skill_id)
            .map(|(skill, body)| SkillContent {
                document_id: skill_id,
                name: skill.name.clone(),
                content: body.clone(),
            }))
    }

    async fn legacy_skill_documents(
        &self,
        _user_id: &RoxUserIdStr<'_>,
    ) -> Result<Vec<LegacySkillDocument>, SkillError> {
        self.check()?;
        Ok(self.legacy.lock().unwrap().clone())
    }

    async fn import_legacy_skill(
        &self,
        _user_id: &RoxUserIdStr<'_>,
        document: LegacySkillDocument,
        markdown: String,
    ) -> Result<(), SkillError> {
        self.legacy
            .lock()
            .unwrap()
            .retain(|pending| pending.document_id != document.document_id);
        let summary = SkillSummary {
            document_id: document.document_id,
            name: document.name,
            description: (!document.description.is_empty()).then_some(document.description),
            updated_at: Some(Utc.timestamp_opt(1_000, 0).unwrap()),
        };
        self.skills.lock().unwrap().insert(0, (summary, markdown));
        Ok(())
    }
}

pub fn user() -> RoxUserIdStr<'static> {
    RoxUserIdStr::try_from("macro|user@example.com".to_string()).unwrap()
}

pub fn skill(id: u128, name: &str, updated_at_secs: Option<i64>) -> SkillSummary {
    SkillSummary {
        document_id: uuid::Uuid::from_u128(id),
        name: name.to_string(),
        description: None,
        updated_at: updated_at_secs.map(|secs| Utc.timestamp_opt(secs, 0).unwrap()),
    }
}

/// Reads Drive skill documents for import.
#[derive(Clone)]
pub struct FakeReader {
    allowed: bool,
    content: Arc<Mutex<Option<Result<String, SkillError>>>>,
    calls: Arc<Mutex<Vec<&'static str>>>,
}

impl FakeReader {
    /// A reader no test expects to be used.
    pub fn unused() -> Self {
        Self {
            allowed: false,
            content: Arc::default(),
            calls: Arc::default(),
        }
    }

    /// A reader of one viewable document.
    pub fn skill() -> Self {
        Self {
            allowed: true,
            content: Arc::new(Mutex::new(Some(Ok(
                "# Review\n\nFollow every step.\n".into()
            )))),
            calls: Arc::default(),
        }
    }
}

impl SkillReader for FakeReader {
    async fn authorize(
        &self,
        user_id: &RoxUserIdStr<'_>,
        document_id: uuid::Uuid,
    ) -> Result<EntityAccessReceipt<ViewAccessLevel>, SkillError> {
        self.calls.lock().unwrap().push("authorize");
        assert_eq!(user_id, &user());
        if !self.allowed {
            return Err(SkillError::AccessDenied(AccessError::Unauthorized));
        }
        Ok(EntityAccessReceipt::dangerously_assert_authenticated_user(
            user(),
            &document_id.to_string(),
            EntityType::Document,
        ))
    }

    async fn markdown(
        &self,
        receipt: EntityAccessReceipt<ViewAccessLevel>,
    ) -> Result<String, SkillError> {
        self.calls.lock().unwrap().push("markdown");
        assert_eq!(receipt.get_authenticated_user().unwrap(), &user());
        self.content
            .lock()
            .unwrap()
            .take()
            .expect("unexpected markdown read")
    }
}

fn legacy(id: u128, name: &str) -> LegacySkillDocument {
    LegacySkillDocument {
        document_id: uuid::Uuid::from_u128(id),
        name: name.to_string(),
        description: "Use when reviewing code".to_string(),
    }
}

/// A service no bot's skill set limits.
fn service(catalog: FakeCatalog, reader: FakeReader) -> SkillServiceImpl<FakeCatalog, FakeReader> {
    SkillServiceImpl::new(catalog, reader, FakeSkillSets::empty())
}

#[tokio::test]
async fn empty_query_is_rejected_without_listing() {
    let service = service(FakeCatalog::failing(), FakeReader::unused());
    assert!(matches!(
        service
            .search_skills(&user(), "  ", SkillMatchType::Partial)
            .await,
        Err(SkillError::InvalidRequest(_))
    ));
}

#[tokio::test]
async fn search_matches_adjacent_name_tokens_newest_first() {
    let service = service(
        FakeCatalog::returning(vec![
            skill(1, "Review code", Some(10)),
            skill(2, "Code review checklist", Some(30)),
            skill(3, "Catch me up", Some(20)),
            skill(4, "Review the code", Some(40)),
        ]),
        FakeReader::unused(),
    );
    let ids = |found: Vec<SkillSummary>| -> Vec<u128> {
        found
            .iter()
            .map(|skill| skill.document_id.as_u128())
            .collect()
    };
    let partial = service
        .search_skills(&user(), "code rev", SkillMatchType::Partial)
        .await
        .unwrap();
    assert_eq!(ids(partial), [2]);
    let exact = service
        .search_skills(&user(), "review", SkillMatchType::Exact)
        .await
        .unwrap();
    assert_eq!(ids(exact), [4, 2, 1]);
}

#[tokio::test]
async fn registry_errors_are_propagated() {
    let service = service(FakeCatalog::failing(), FakeReader::unused());
    assert!(matches!(
        service.list_skills(&user()).await,
        Err(SkillError::ListFailed(_))
    ));
    assert!(matches!(
        service.read_skill(&user(), uuid::Uuid::from_u128(1)).await,
        Err(SkillError::ListFailed(_))
    ));
}

#[tokio::test]
async fn listing_imports_drive_skills_under_their_document_ids() {
    let service = service(
        FakeCatalog::returning(vec![skill(1, "Catch me up", Some(10))])
            .with_legacy(legacy(5, "Review code")),
        FakeReader::skill(),
    );
    let listed = service.list_skills(&user()).await.unwrap();
    let ids: Vec<u128> = listed
        .iter()
        .map(|skill| skill.document_id.as_u128())
        .collect();
    assert_eq!(ids, [5, 1]);
    assert_eq!(
        listed[0].description.as_deref(),
        Some("Use when reviewing code")
    );

    // A second listing finds nothing left to import.
    service.list_skills(&user()).await.unwrap();
    assert_eq!(
        *service.legacy_reader.calls.lock().unwrap(),
        ["authorize", "markdown"]
    );
    let read = service
        .read_skill(&user(), uuid::Uuid::from_u128(5))
        .await
        .unwrap();
    assert_eq!(read.content, "# Review\n\nFollow every step.\n");
}

#[tokio::test]
async fn reading_an_unimported_drive_skill_imports_it_first() {
    let service = service(
        FakeCatalog::default().with_legacy(legacy(5, "Review code")),
        FakeReader::skill(),
    );
    let read = service
        .read_skill(&user(), uuid::Uuid::from_u128(5))
        .await
        .unwrap();
    assert_eq!(read.name, "Review code");
    assert_eq!(read.content, "# Review\n\nFollow every step.\n");
}

#[tokio::test]
async fn a_drive_skill_the_user_cannot_view_is_not_imported() {
    let service = service(
        FakeCatalog::default().with_legacy(legacy(5, "Review code")),
        FakeReader::unused(),
    );
    assert!(service.list_skills(&user()).await.unwrap().is_empty());
    assert!(matches!(
        service.read_skill(&user(), uuid::Uuid::from_u128(5)).await,
        Err(SkillError::NotASkill)
    ));
    assert!(
        !service
            .legacy_reader
            .calls
            .lock()
            .unwrap()
            .contains(&"markdown")
    );
}

#[tokio::test]
async fn routable_skills_are_the_registry_skills_newest_first() {
    let service = service(
        FakeCatalog::returning(vec![skill(1, "Old", Some(1)), skill(2, "New", Some(2))]),
        FakeReader::unused(),
    )
    .with_extension_skills(std::sync::Arc::new(FakeExtensions(Some(vec![
        package_skill(900, "Work cost"),
    ]))));
    let ids: Vec<u128> = service
        .list_routable_skills(&user())
        .await
        .unwrap()
        .iter()
        .map(|skill| skill.document_id.as_u128())
        .collect();
    assert_eq!(ids, [2, 1]);
}

/// The skills of the enabled packages, or a failing extension platform.
pub struct FakeExtensions(pub Option<Vec<crate::model::ExtensionSkill>>);

impl crate::ports::ExtensionSkillSource for FakeExtensions {
    fn extension_skills<'a>(
        &'a self,
        _user_id: &'a RoxUserIdStr<'a>,
    ) -> futures::future::BoxFuture<'a, Result<Vec<crate::model::ExtensionSkill>, SkillError>> {
        let result = self.0.clone().ok_or_else(|| {
            SkillError::ListFailed(anyhow::anyhow!("extension platform unavailable"))
        });
        Box::pin(async move { result })
    }
}

fn package_skill(id: u128, name: &str) -> crate::model::ExtensionSkill {
    crate::model::ExtensionSkill {
        id: uuid::Uuid::from_u128(id),
        name: name.to_string(),
        package_id: "rox.work-cost".to_string(),
        description: "Estimate the cost of a task.".to_string(),
        markdown: "# Work cost\n".to_string(),
    }
}

fn with_packages(
    catalog: FakeCatalog,
    skills: Option<Vec<crate::model::ExtensionSkill>>,
) -> SkillServiceImpl<FakeCatalog, FakeReader> {
    service(catalog, FakeReader::unused())
        .with_extension_skills(std::sync::Arc::new(FakeExtensions(skills)))
}

#[tokio::test]
async fn an_enabled_package_skill_is_listed_with_its_package_and_read() {
    let service = with_packages(
        FakeCatalog::default(),
        Some(vec![package_skill(900, "Work cost")]),
    );
    let listed = service.list_skills(&user()).await.unwrap();
    let skill = listed
        .iter()
        .find(|skill| skill.document_id == uuid::Uuid::from_u128(900))
        .unwrap();
    assert_eq!(skill.name, "Work cost (rox.work-cost)");
    assert_eq!(
        skill.description.as_deref(),
        Some("Estimate the cost of a task.")
    );

    let read = service
        .read_skill(&user(), uuid::Uuid::from_u128(900))
        .await
        .unwrap();
    assert_eq!(read.content, "# Work cost\n");
    assert!(service.legacy_reader.calls.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_disabled_package_skill_is_gone_and_its_old_id_is_refused() {
    let service = with_packages(FakeCatalog::default(), Some(vec![]));
    let listed = service.list_skills(&user()).await.unwrap();
    assert!(listed.is_empty());
    assert!(matches!(
        service
            .read_skill(&user(), uuid::Uuid::from_u128(900))
            .await,
        Err(SkillError::NotASkill)
    ));
}

#[tokio::test]
async fn a_user_skill_hides_a_package_skill_of_the_same_name() {
    let service = with_packages(
        FakeCatalog::returning(vec![skill(7, "work COST", Some(10))]),
        Some(vec![
            package_skill(900, "Work cost"),
            package_skill(901, "Other"),
        ]),
    );
    let ids: Vec<u128> = service
        .list_skills(&user())
        .await
        .unwrap()
        .iter()
        .map(|skill| skill.document_id.as_u128())
        .collect();
    assert_eq!(ids, [7, 901]);
}

#[tokio::test]
async fn a_failing_extension_platform_leaves_the_usual_skills() {
    let service = with_packages(
        FakeCatalog::returning(vec![skill(7, "Review", Some(10))]),
        None,
    );
    let listed = service.list_skills(&user()).await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].document_id, uuid::Uuid::from_u128(7));
}

#[tokio::test]
async fn search_finds_package_skills_by_name() {
    let service = with_packages(
        FakeCatalog::default(),
        Some(vec![package_skill(900, "Work cost")]),
    );
    let found = service
        .search_skills(&user(), "work", SkillMatchType::Partial)
        .await
        .unwrap();
    assert!(
        found
            .iter()
            .any(|skill| skill.document_id == uuid::Uuid::from_u128(900))
    );
}

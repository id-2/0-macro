#![cfg_attr(not(test), allow(dead_code, unused_imports))]
use std::sync::Mutex;

use chrono::{TimeZone, Utc};
use entity_access_core::models::{AccessError, EntityAccessReceipt, EntityType, ViewAccessLevel};

use crate::model::SkillDocumentMetadata;

pub use skill_sets::FakeSkillSets;

mod skill_sets;

use super::*;

#[derive(Clone)]
pub struct FakeSearcher {
    results: Arc<Mutex<Option<Result<Vec<SkillSummary>, SkillError>>>>,
}

impl FakeSearcher {
    pub fn returning(results: Vec<SkillSummary>) -> Self {
        Self {
            results: Arc::new(Mutex::new(Some(Ok(results)))),
        }
    }

    pub fn failing() -> Self {
        Self {
            results: Arc::new(Mutex::new(Some(Err(SkillError::SearchFailed(
                anyhow::anyhow!("search service unavailable"),
            ))))),
        }
    }

    pub fn unused() -> Self {
        Self {
            results: Arc::new(Mutex::new(None)),
        }
    }
}

impl SkillSearcher for FakeSearcher {
    async fn search_skills_by_name(
        &self,
        _user_id: &RoxUserIdStr<'_>,
        _query: &str,
        _match_type: SkillMatchType,
    ) -> Result<Vec<SkillSummary>, SkillError> {
        self.results
            .lock()
            .unwrap()
            .take()
            .expect("searcher called more than once")
    }
}

#[derive(Clone)]
pub struct FakeLister {
    results: Arc<Mutex<Option<Result<Vec<SkillSummary>, SkillError>>>>,
}

impl FakeLister {
    pub fn returning(results: Vec<SkillSummary>) -> Self {
        Self {
            results: Arc::new(Mutex::new(Some(Ok(results)))),
        }
    }

    pub fn failing() -> Self {
        Self {
            results: Arc::new(Mutex::new(Some(Err(SkillError::ListFailed(
                anyhow::anyhow!("soup service unavailable"),
            ))))),
        }
    }

    pub fn unused() -> Self {
        Self {
            results: Arc::new(Mutex::new(None)),
        }
    }
}

impl SkillLister for FakeLister {
    async fn list_skills(
        &self,
        _user_id: &RoxUserIdStr<'_>,
        _limit: u16,
    ) -> Result<Vec<SkillSummary>, SkillError> {
        self.results
            .lock()
            .unwrap()
            .take()
            .expect("lister called more than once")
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

#[tokio::test]
async fn empty_query_is_rejected_without_calling_the_searcher() {
    let service = discovery_service(FakeSearcher::returning(vec![]), FakeLister::unused());

    let error = service
        .search_skills(&user(), "   ", SkillMatchType::Partial)
        .await
        .unwrap_err();

    assert!(matches!(error, SkillError::InvalidRequest(_)));
}

#[tokio::test]
async fn search_results_are_sorted_most_recently_updated_first() {
    let service = discovery_service(
        FakeSearcher::returning(vec![
            skill(1, "older", Some(100)),
            skill(2, "newest", Some(300)),
            skill(3, "never-updated", None),
            skill(4, "newer", Some(200)),
        ]),
        FakeLister::unused(),
    );

    // A query no system skill name matches, so only searcher results return.
    let results = service
        .search_skills(&user(), "quarterly report", SkillMatchType::Partial)
        .await
        .unwrap();

    let names: Vec<&str> = results.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, vec!["newest", "newer", "older", "never-updated"]);
}

#[tokio::test]
async fn search_includes_matching_system_skills() {
    let service = discovery_service(FakeSearcher::returning(vec![]), FakeLister::unused());

    let results = service
        .search_skills(&user(), "catch me up", SkillMatchType::Partial)
        .await
        .unwrap();

    assert_eq!(
        results,
        vec![SkillSummary {
            document_id: system_skills::catch_me_up::SKILL.id(),
            name: "Catch Me Up".to_string(),
            description: None,
            updated_at: None,
        }]
    );
}

#[tokio::test]
async fn search_excludes_non_matching_system_skills() {
    // "yester" alone only prefix-matches when partial; exact must not match.
    let partial = discovery_service(FakeSearcher::returning(vec![]), FakeLister::unused())
        .search_skills(&user(), "yester", SkillMatchType::Partial)
        .await
        .unwrap();
    let exact = discovery_service(FakeSearcher::returning(vec![]), FakeLister::unused())
        .search_skills(&user(), "yester", SkillMatchType::Exact)
        .await
        .unwrap();

    assert_eq!(partial.len(), 1);
    assert!(exact.is_empty());
}

#[tokio::test]
async fn system_skill_matching_requires_adjacent_tokens() {
    let service = discovery_service(FakeSearcher::returning(vec![]), FakeLister::unused());

    // "catch up" skips the middle token, so the phrase must not match.
    let results = service
        .search_skills(&user(), "catch up", SkillMatchType::Partial)
        .await
        .unwrap();

    assert!(results.is_empty());
}

#[tokio::test]
async fn searcher_errors_are_propagated() {
    let service = discovery_service(FakeSearcher::failing(), FakeLister::unused());

    let error = service
        .search_skills(&user(), "skill", SkillMatchType::Partial)
        .await
        .unwrap_err();

    assert!(matches!(error, SkillError::SearchFailed(_)));
}

#[tokio::test]
async fn listed_skills_are_sorted_most_recently_updated_first() {
    let service = discovery_service(
        FakeSearcher::unused(),
        FakeLister::returning(vec![
            skill(1, "older", Some(100)),
            skill(2, "newest", Some(300)),
            skill(3, "never-updated", None),
        ]),
    );

    let results = service.list_skills(&user()).await.unwrap();

    let names: Vec<&str> = results.iter().map(|s| s.name.as_str()).collect();
    // System skills have no update timestamp, so they sort with (after, by
    // id) the never-updated user skills.
    assert_eq!(names.first(), Some(&"newest"));
    assert_eq!(names.get(1), Some(&"older"));
    assert!(names.contains(&"never-updated"));
    for system in system_skills::SYSTEM_SKILLS {
        assert!(names.contains(&system.name));
    }
}

#[tokio::test]
async fn listing_always_includes_system_skills() {
    let service = discovery_service(FakeSearcher::unused(), FakeLister::returning(vec![]));

    let results = service.list_skills(&user()).await.unwrap();

    let names: Vec<&str> = results.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names.len(), system_skills::SYSTEM_SKILLS.len());
    for system in system_skills::SYSTEM_SKILLS {
        assert!(names.contains(&system.name));
    }
}

#[tokio::test]
async fn lister_errors_are_propagated() {
    let service = discovery_service(FakeSearcher::unused(), FakeLister::failing());

    let error = service.list_skills(&user()).await.unwrap_err();

    assert!(matches!(error, SkillError::ListFailed(_)));
}

fn discovery_service(
    searcher: FakeSearcher,
    lister: FakeLister,
) -> SkillServiceImpl<FakeSearcher, FakeLister, FakeReader> {
    SkillServiceImpl::new(
        searcher,
        lister,
        FakeReader::unused(),
        FakeSkillSets::empty(),
    )
}

#[derive(Clone)]
pub struct FakeReader {
    allowed: bool,
    document: Option<SkillDocumentMetadata>,
    content: Arc<Mutex<Option<Result<String, SkillError>>>>,
    calls: Arc<Mutex<Vec<&'static str>>>,
}

impl FakeReader {
    pub fn unused() -> Self {
        Self {
            allowed: false,
            document: None,
            content: Arc::new(Mutex::new(None)),
            calls: Arc::new(Mutex::new(vec![])),
        }
    }

    pub fn skill() -> Self {
        Self {
            allowed: true,
            document: Some(SkillDocumentMetadata {
                name: "Review code".into(),
                sub_type: Some(document_sub_type::DocumentSubType::Skill),
                file_type: Some("md".into()),
                deleted: false,
            }),
            content: Arc::new(Mutex::new(Some(Ok(
                "# Review\n\nFollow every step.\n".into()
            )))),
            calls: Arc::new(Mutex::new(vec![])),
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

    async fn metadata(
        &self,
        receipt: &EntityAccessReceipt<ViewAccessLevel>,
    ) -> Result<SkillDocumentMetadata, SkillError> {
        self.calls.lock().unwrap().push("metadata");
        assert_eq!(receipt.get_authenticated_user().unwrap(), &user());
        self.document
            .clone()
            .ok_or_else(|| SkillError::ReadFailed(anyhow::anyhow!("missing document")))
    }

    /// Skill 1 alone has a description.
    async fn descriptions(
        &self,
        document_ids: &[uuid::Uuid],
    ) -> Result<std::collections::HashMap<uuid::Uuid, String>, SkillError> {
        Ok(document_ids
            .iter()
            .filter(|id| **id == uuid::Uuid::from_u128(1))
            .map(|id| (*id, "Use when reviewing code; not writing it".to_string()))
            .collect())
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

fn reading_service(reader: FakeReader) -> SkillServiceImpl<FakeSearcher, FakeLister, FakeReader> {
    SkillServiceImpl::new(
        FakeSearcher::unused(),
        FakeLister::unused(),
        reader,
        FakeSkillSets::empty(),
    )
}

#[tokio::test]
async fn read_returns_complete_markdown_after_authorization() {
    let service = reading_service(FakeReader::skill());
    let id = uuid::Uuid::from_u128(1);
    let result = service.read_skill(&user(), id).await.unwrap();
    assert_eq!(
        result,
        SkillContent {
            document_id: id,
            name: "Review code".into(),
            content: "# Review\n\nFollow every step.\n".into()
        }
    );
    assert_eq!(
        *service.reader.calls.lock().unwrap(),
        ["authorize", "metadata", "markdown"]
    );
}

#[tokio::test]
async fn denied_reads_never_fetch_metadata_or_content() {
    let service = reading_service(FakeReader::unused());
    assert!(matches!(
        service.read_skill(&user(), uuid::Uuid::from_u128(1)).await,
        Err(SkillError::AccessDenied(_))
    ));
    assert_eq!(*service.reader.calls.lock().unwrap(), ["authorize"]);
}

#[tokio::test]
async fn non_skills_deleted_documents_and_non_markdown_are_rejected_before_content() {
    for invalid in 0..3 {
        let mut reader = FakeReader::skill();
        let document = reader.document.as_mut().unwrap();
        match invalid {
            0 => document.sub_type = None,
            1 => document.deleted = true,
            _ => document.file_type = Some("pdf".into()),
        }
        let service = reading_service(reader);
        assert!(matches!(
            service.read_skill(&user(), uuid::Uuid::from_u128(1)).await,
            Err(SkillError::NotASkill)
        ));
        assert_eq!(
            *service.reader.calls.lock().unwrap(),
            ["authorize", "metadata"]
        );
    }
}

#[tokio::test]
async fn listed_system_skills_can_be_read_without_document_access() {
    let service = discovery_service(FakeSearcher::unused(), FakeLister::returning(vec![]));
    for summary in service.list_skills(&user()).await.unwrap() {
        let result = service
            .read_skill(&user(), summary.document_id)
            .await
            .unwrap();
        assert_eq!(result.name, summary.name);
        assert_eq!(
            result.content,
            system_skills::system_skill(summary.document_id)
                .unwrap()
                .render_content()
        );
    }
    assert!(service.reader.calls.lock().unwrap().is_empty());
}

#[tokio::test]
async fn missing_documents_and_content_failures_are_propagated() {
    let mut missing = FakeReader::skill();
    missing.document = None;
    let service = reading_service(missing);
    assert!(matches!(
        service.read_skill(&user(), uuid::Uuid::from_u128(1)).await,
        Err(SkillError::ReadFailed(_))
    ));
    assert_eq!(
        *service.reader.calls.lock().unwrap(),
        ["authorize", "metadata"]
    );

    let reader = FakeReader::skill();
    *reader.content.lock().unwrap() = Some(Err(SkillError::ReadFailed(anyhow::anyhow!(
        "lexical unavailable"
    ))));
    let service = reading_service(reader);
    assert!(matches!(
        service.read_skill(&user(), uuid::Uuid::from_u128(1)).await,
        Err(SkillError::ReadFailed(_))
    ));
}

#[tokio::test]
async fn listings_carry_the_descriptions_skills_have() {
    let service = || {
        discovery_service(
            FakeSearcher::unused(),
            FakeLister::returning(vec![
                skill(1, "review", Some(100)),
                skill(2, "notes", Some(200)),
            ]),
        )
    };

    let listed = service().list_skills(&user()).await.unwrap();
    let routable = service().list_routable_skills(&user()).await.unwrap();

    for results in [&listed, &routable] {
        let described = results
            .iter()
            .find(|skill| skill.document_id == uuid::Uuid::from_u128(1))
            .unwrap();
        assert_eq!(
            described.description.as_deref(),
            Some("Use when reviewing code; not writing it")
        );
        let undescribed = results
            .iter()
            .find(|skill| skill.document_id == uuid::Uuid::from_u128(2))
            .unwrap();
        assert_eq!(undescribed.description, None);
    }
}

#[tokio::test]
async fn only_the_users_skills_are_routable_newest_first() {
    let service = discovery_service(
        FakeSearcher::unused(),
        FakeLister::returning(vec![
            skill(1, "older", Some(100)),
            skill(2, "newer", Some(300)),
        ]),
    );

    let routable = service.list_routable_skills(&user()).await.unwrap();

    let names: Vec<&str> = routable.iter().map(|skill| skill.name.as_str()).collect();
    assert_eq!(names, ["newer", "older"]);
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
    lister: FakeLister,
    reader: FakeReader,
    skills: Option<Vec<crate::model::ExtensionSkill>>,
) -> SkillServiceImpl<FakeSearcher, FakeLister, FakeReader> {
    SkillServiceImpl::new(
        FakeSearcher::unused(),
        lister,
        reader,
        FakeSkillSets::empty(),
    )
    .with_extension_skills(std::sync::Arc::new(FakeExtensions(skills)))
}

#[tokio::test]
async fn an_enabled_package_skill_is_listed_with_its_package_and_read_without_document_access() {
    let service = with_packages(
        FakeLister::returning(vec![]),
        FakeReader::unused(),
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
    assert!(service.reader.calls.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_disabled_package_skill_is_gone_and_its_old_id_is_refused() {
    let service = with_packages(
        FakeLister::returning(vec![]),
        FakeReader::unused(),
        Some(vec![]),
    );
    let listed = service.list_skills(&user()).await.unwrap();
    assert!(
        listed
            .iter()
            .all(|skill| skill.document_id != uuid::Uuid::from_u128(900))
    );
    assert!(matches!(
        service
            .read_skill(&user(), uuid::Uuid::from_u128(900))
            .await,
        Err(SkillError::AccessDenied(_))
    ));
}

#[tokio::test]
async fn a_user_skill_hides_a_package_skill_of_the_same_name() {
    let service = with_packages(
        FakeLister::returning(vec![skill(7, "work COST", Some(10))]),
        FakeReader::unused(),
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
        .filter(|id| [7, 900, 901].contains(id))
        .collect();
    assert_eq!(ids, [7, 901]);
}

#[tokio::test]
async fn a_failing_extension_platform_leaves_the_usual_skills() {
    let service = with_packages(
        FakeLister::returning(vec![skill(7, "Review", Some(10))]),
        FakeReader::unused(),
        None,
    );
    let listed = service.list_skills(&user()).await.unwrap();
    assert_eq!(listed[0].document_id, uuid::Uuid::from_u128(7));
    assert_eq!(listed.len(), 1 + system_skills::SYSTEM_SKILLS.len());
}

#[tokio::test]
async fn search_finds_package_skills_by_name() {
    let service = SkillServiceImpl::new(
        FakeSearcher::returning(vec![]),
        FakeLister::unused(),
        FakeReader::unused(),
        FakeSkillSets::empty(),
    )
    .with_extension_skills(std::sync::Arc::new(FakeExtensions(Some(vec![
        package_skill(900, "Work cost"),
    ]))));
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

#[tokio::test]
async fn package_skills_are_not_routed_without_being_asked() {
    let service = with_packages(
        FakeLister::returning(vec![]),
        FakeReader::unused(),
        Some(vec![package_skill(900, "Work cost")]),
    );
    assert!(
        service
            .list_routable_skills(&user())
            .await
            .unwrap()
            .is_empty()
    );
}

use super::*;
use agent_object_access_core::models::AccessLevel;

const AGENT: &str = "macro|agent-1@agents.macro.invalid";

fn updated() -> DateTime<Utc> {
    DateTime::<Utc>::default() + Days::new(3)
}

fn named_document(number: u128) -> SoupDocument {
    let mut document = soup_document_uuid_with_updated(Uuid::from_u128(number), updated());
    document.name = format!("secret title {number}");
    document.sha = Some("secret sha".to_owned());
    document.project_id = Some(Uuid::from_u128(99));
    document
}

/// A repository listing documents 1 to `count`, which withholds `levels`.
fn repo(count: u128, levels: Vec<(u128, AccessLevel)>) -> MockSoupRepo {
    let mut repo = MockSoupRepo::new();
    repo.expect_unexpanded_generic_cursor_soup()
        .returning(move |_| {
            Box::pin(async move {
                Ok((1..=count)
                    .map(|number| SoupItem::Document(named_document(number)))
                    .collect())
            })
        });
    repo.expect_withheld_from_agent()
        .withf(|user, _, threads| user.as_ref() == AGENT && threads.is_empty())
        .times(1)
        .returning(move |_, _, _| {
            let levels = levels
                .iter()
                .map(|(number, level)| (Uuid::from_u128(*number), *level))
                .collect();
            Box::pin(async move { Ok(levels) })
        });
    repo
}

fn service(
    repo: MockSoupRepo,
) -> SoupImpl<
    MockSoupRepo,
    FrecencyQueryServiceImpl<MockFrecencyStorage>,
    NoopEmailPreviewService,
    NoopCommsService,
    NoopCallRecordQueryService,
    NoOpCrmService,
    NoopPullRequestListing,
> {
    SoupImpl::new(
        repo,
        FrecencyQueryServiceImpl::new(MockFrecencyStorage::new()),
        NoopEmailPreviewService,
        NoopCommsService,
        NoopCallRecordQueryService,
        NoOpCrmService,
        NoopPullRequestListing,
    )
}

fn request(user: &'static str, filters: EntityFilters) -> SoupRequest<EntityFilters> {
    SoupRequest {
        soup_type: SoupType::UnExpanded,
        limit: 50,
        cursor: SoupQuery::new_sort_simple(SimpleSortMethod::UpdatedAt, filters),
        sort_direction: SoupSortDirection::Desc,
        user: RoxUserIdStr::parse_from_str(user).unwrap(),
        email_preview_view: PreviewView::StandardLabel(
            email_core::models::PreviewViewStandardLabel::All,
        ),
        link_ids: vec![],
    }
}

async fn listed(repo: MockSoupRepo, filters: EntityFilters) -> Vec<SoupDocument> {
    let mut documents: Vec<_> = service(repo)
        .get_user_soup(request(AGENT, filters), None)
        .await
        .unwrap()
        .into_simple()
        .unwrap()
        .items
        .into_iter()
        .map(|item| match item {
            SoupItem::Document(document) => document,
            _ => panic!("only documents are listed"),
        })
        .collect();
    documents.sort_by_key(|document| document.id);
    documents
}

#[tokio::test]
async fn an_agent_sees_what_its_level_allows_of_each_document() {
    let documents = listed(
        repo(
            4,
            vec![
                (1, AccessLevel::Hidden),
                (2, AccessLevel::Discover),
                (3, AccessLevel::ReadMetadata),
            ],
        ),
        EntityFilters::default(),
    )
    .await;

    let ids: Vec<_> = documents.iter().map(|item| item.id.as_u128()).collect();
    assert_eq!(ids, [2, 3, 4]);
    for restricted in &documents[..2] {
        assert!(!format!("{restricted:?}").contains("secret"));
    }
    assert_eq!(documents[0].updated_at, DateTime::UNIX_EPOCH);
    assert_eq!(documents[1].updated_at, updated());
    assert_eq!(documents[2].name, "secret title 4");
}

#[tokio::test]
async fn a_filtered_list_does_not_tell_an_agent_what_matched() {
    let filters = serde_json::from_value(serde_json::json!({
        "document_filters": { "document_ids": [Uuid::from_u128(1), Uuid::from_u128(2)] }
    }))
    .unwrap();
    let documents = listed(repo(2, vec![(1, AccessLevel::ReadMetadata)]), filters).await;

    let ids: Vec<_> = documents.iter().map(|item| item.id.as_u128()).collect();
    assert_eq!(ids, [2]);
}

#[tokio::test]
async fn a_failed_level_read_fails_the_page() {
    let mut repo = MockSoupRepo::new();
    repo.expect_unexpanded_generic_cursor_soup()
        .returning(|_| Box::pin(async { Ok(vec![SoupItem::Document(named_document(1))]) }));
    repo.expect_withheld_from_agent()
        .returning(|_, _, _| Box::pin(async { Err(anyhow::anyhow!("no levels")) }));

    let page = service(repo)
        .get_user_soup(request(AGENT, EntityFilters::default()), None)
        .await;
    assert!(page.is_err());
}

/// Every other test here runs as a person against a mock that would fail on
/// this call; this one says so.
#[tokio::test]
async fn a_persons_page_never_reads_levels() {
    let mut repo = MockSoupRepo::new();
    repo.expect_unexpanded_generic_cursor_soup()
        .returning(|_| Box::pin(async { Ok(vec![SoupItem::Document(named_document(1))]) }));
    repo.expect_withheld_from_agent().times(0);

    let page = service(repo)
        .get_user_soup(
            request("macro|test@example.com", EntityFilters::default()),
            None,
        )
        .await
        .unwrap()
        .into_simple()
        .unwrap();
    assert_eq!(page.items.len(), 1);
}

#[tokio::test]
async fn grouped_lists_leave_withheld_documents_out() {
    let mut repo = MockSoupRepo::new();
    repo.expect_expanded_grouped_cursor_soup()
        .returning(|_| Box::pin(async { Ok(grouped_rows().into_iter()) }));
    repo.expect_withheld_from_agent().returning(|_, _, _| {
        Box::pin(async { Ok([(Uuid::from_u128(1), AccessLevel::ReadMetadata)].into()) })
    });

    let mut request = grouped_request();
    request.user_id = RoxUserIdStr::parse_from_str(AGENT).unwrap();
    let ids: Vec<_> = service(repo)
        .get_user_soup_grouped_without_properties(request)
        .await
        .unwrap()
        .map(|row| row.item.id().as_u128())
        .collect();
    assert_eq!(ids, [2, 3]);
}

#[tokio::test]
async fn attention_pages_leave_withheld_documents_out() {
    let mut repo = MockSoupRepo::new();
    repo.expect_attention_soup_page().returning(|_| {
        let rows = [1, 2]
            .map(|number| attention::candidate(Uuid::from_u128(number), Some(updated()), None))
            .to_vec();
        Box::pin(async move { Ok(rows) })
    });
    repo.expect_expanded_soup_by_ids_with_projection()
        .returning(|_| {
            Box::pin(async {
                Ok([1, 2]
                    .map(|number| SoupProjectionHydration {
                        sort_key: None,
                        item: SoupItem::Document(named_document(number)),
                        document_server_facts: None,
                    })
                    .into())
            })
        });
    repo.expect_withheld_from_agent().returning(|_, _, _| {
        Box::pin(async { Ok([(Uuid::from_u128(1), AccessLevel::Discover)].into()) })
    });

    let mut request = attention::work_feed_request(2);
    request.user = RoxUserIdStr::parse_from_str(AGENT).unwrap();
    let page = attention::service(repo)
        .get_attention_page(request, None)
        .await
        .unwrap();
    let ids: Vec<_> = page
        .items
        .iter()
        .map(|item| item.hydration.item.id().as_u128())
        .collect();
    assert_eq!(ids, [2]);
}

#[tokio::test]
async fn unread_marks_leave_withheld_objects_out() {
    let mut repo = MockSoupRepo::new();
    repo.expect_attention_unread_entities()
        .returning(|_, _, _| {
            let entities = [
                (EntityType::Document, 1),
                (EntityType::Document, 2),
                (EntityType::EmailThread, 3),
                (EntityType::Channel, 1),
            ]
            .map(|(kind, id)| kind.with_entity_string(Uuid::from_u128(id).to_string()));
            Box::pin(async move { Ok(entities.into()) })
        });
    repo.expect_withheld_from_agent().returning(|_, _, _| {
        let levels = [1, 3].map(|id| (Uuid::from_u128(id), AccessLevel::Hidden));
        Box::pin(async move { Ok(levels.into()) })
    });

    let unread = service(repo)
        .get_attention_unread_entities(RoxUserIdStr::parse_from_str(AGENT).unwrap(), vec![], 10)
        .await
        .unwrap();
    assert_eq!(
        unread,
        [
            EntityType::Document.with_entity_string(Uuid::from_u128(2).to_string()),
            EntityType::Channel.with_entity_string(Uuid::from_u128(1).to_string()),
        ]
    );
}

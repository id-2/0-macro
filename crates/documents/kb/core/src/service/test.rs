use std::sync::{Arc, Mutex};

use chrono::Utc;
use uuid::Uuid;

use super::*;
use crate::models::{
    CaptureSource, ExtractedPayload, InboxState, KbDatabase, KbGroup, KbRecordDetail,
    KbRecordSummary, KbSmartGroup, KbSmartGroupConfig, KbSmartGroupRunResult, kb_record_uri,
};

#[derive(Default, Clone)]
struct FakeRepo {
    records: Arc<Mutex<Vec<(String, KbRecordDetail)>>>,
}

impl KbRepository for FakeRepo {
    async fn bootstrap(&self, user_id: &str) -> Result<KbBootstrapResponse, KbError> {
        Ok(KbBootstrapResponse {
            default_database_id: Uuid::nil(),
            inbox_count: 0,
            databases: vec![KbDatabase {
                id: Uuid::nil(),
                user_id: user_id.to_string(),
                team_id: None,
                root_project_id: "proj-root".to_string(),
                name: "Inbox".to_string(),
                description: String::new(),
                is_default_inbox: true,
                created_at: Utc::now(),
                updated_at: Utc::now(),
            }],
            groups: vec![],
            smart_groups: vec![],
        })
    }

    async fn create_database(
        &self,
        user_id: &str,
        cmd: &CreateKbDatabaseCommand,
    ) -> Result<KbDatabase, KbError> {
        Ok(KbDatabase {
            id: Uuid::now_v7(),
            user_id: user_id.to_string(),
            team_id: cmd.team_id.map(|id| id.to_string()),
            root_project_id: "proj-1".to_string(),
            name: cmd.name.clone(),
            description: cmd.description.clone(),
            is_default_inbox: false,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        })
    }

    async fn create_group(
        &self,
        _user_id: &str,
        cmd: &CreateKbGroupCommand,
    ) -> Result<KbGroup, KbError> {
        Ok(KbGroup {
            project_id: "grp-1".to_string(),
            kb_database_id: cmd.database_id,
            parent_project_id: cmd.parent_group_id.clone(),
            name: cmd.name.clone(),
            is_inbox_group: false,
            icon: cmd.icon.clone(),
            record_count: 0,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        })
    }

    async fn create_record(
        &self,
        user_id: &str,
        cmd: &CreateKbRecordCommand,
        extracted: &ExtractedPayload,
    ) -> Result<KbRecordSummary, KbError> {
        let id = Uuid::now_v7().to_string();
        let now = Utc::now();
        let summary = KbRecordSummary {
            id: id.clone(),
            uri: kb_record_uri(&id),
            kb_database_id: cmd.database_id.unwrap_or_else(Uuid::nil),
            group_id: cmd.group_id.clone(),
            group_name: None,
            name: extracted.name.clone(),
            file_type: extracted.file_type.clone(),
            inbox_state: InboxState::Inbox,
            capture_source: cmd.capture_source.unwrap_or(CaptureSource::Upload),
            source_url: cmd.source_url.clone(),
            byte_size: extracted.byte_size,
            snippet: extracted.snippet.clone(),
            rank: 1.0,
            tags: vec![],
            created_at: now,
            updated_at: now,
        };
        let detail = KbRecordDetail {
            id: id.clone(),
            uri: summary.uri.clone(),
            kb_database_id: summary.kb_database_id,
            group_id: summary.group_id.clone(),
            group_name: None,
            name: summary.name.clone(),
            file_type: summary.file_type.clone(),
            inbox_state: summary.inbox_state,
            capture_source: summary.capture_source,
            source_url: summary.source_url.clone(),
            source_meta: extracted.source_meta.clone(),
            eml_headers: None,
            byte_size: summary.byte_size,
            content_sha256: Some(extracted.content_sha256.clone()),
            extracted_text: extracted.extracted_text.clone(),
            tags: vec![],
            inbound_links: vec![],
            outbound_links: vec![],
            see_also: vec![],
            created_at: now,
            updated_at: now,
        };
        self.records
            .lock()
            .unwrap()
            .push((user_id.to_string(), detail));
        Ok(summary)
    }

    async fn get_record(
        &self,
        user_id: &str,
        document_id: &str,
    ) -> Result<KbRecordDetail, KbError> {
        self.records
            .lock()
            .unwrap()
            .iter()
            .find(|(owner, rec)| owner == user_id && rec.id == document_id)
            .map(|(_, rec)| rec.clone())
            .ok_or(KbError::NotFound)
    }

    async fn update_record(
        &self,
        _user_id: &str,
        _document_id: &str,
        _cmd: &UpdateKbRecordCommand,
        _mentioned_document_ids: Option<&[String]>,
    ) -> Result<KbRecordDetail, KbError> {
        Err(KbError::NotFound)
    }

    async fn update_record_tags(
        &self,
        _user_id: &str,
        _document_id: &str,
        _cmd: &UpdateKbRecordTagsCommand,
    ) -> Result<Vec<KbTag>, KbError> {
        Ok(vec![])
    }

    async fn search(
        &self,
        _user_id: &str,
        query: &KbSearchQuery,
    ) -> Result<KbSearchResult, KbError> {
        let clamped = query.limit.expect("search service always clamps limit");
        assert!((1..=MAX_KB_LIMIT).contains(&clamped));
        if query.query.is_none() && query.tag_names.is_empty() {
            assert_eq!(clamped, MAX_KB_LIMIT);
        }
        if query.tag_names.iter().any(|t| t == "research") {
            assert_eq!(query.query.as_deref(), Some("hnsw"));
            assert!(query.tag_names.iter().any(|t| t == "q3 plan"));
            assert!(query.tag_names.iter().any(|t| t == "🎉"));
        }
        Ok(KbSearchResult {
            items: vec![],
            total_count: 0,
            next_cursor: None,
        })
    }

    async fn create_smart_group(
        &self,
        user_id: &str,
        cmd: &CreateKbSmartGroupCommand,
    ) -> Result<KbSmartGroup, KbError> {
        Ok(KbSmartGroup {
            id: Uuid::now_v7(),
            name: cmd.name.clone(),
            user_id: user_id.to_string(),
            shared_team_id: cmd.shared_team_id,
            revision: 1,
            config: KbSmartGroupConfig {
                predicate: cmd.predicate.clone(),
                sort: cmd.sort,
                sort_direction: cmd.sort_direction,
                limit: cmd.limit.unwrap_or(DEFAULT_KB_LIMIT),
                ..KbSmartGroupConfig::default()
            },
            match_count: 0,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        })
    }

    async fn update_smart_group(
        &self,
        user_id: &str,
        smart_group_id: Uuid,
        cmd: &UpdateKbSmartGroupCommand,
    ) -> Result<KbSmartGroup, KbError> {
        Ok(KbSmartGroup {
            id: smart_group_id,
            name: cmd.name.clone().unwrap_or_else(|| "Updated".to_string()),
            user_id: user_id.to_string(),
            shared_team_id: None,
            revision: cmd.revision.unwrap_or(1) + 1,
            config: KbSmartGroupConfig {
                predicate: cmd.predicate.clone().unwrap_or_default(),
                sort: cmd.sort.unwrap_or_default(),
                sort_direction: cmd.sort_direction.unwrap_or_default(),
                limit: cmd.limit.unwrap_or(DEFAULT_KB_LIMIT),
                ..KbSmartGroupConfig::default()
            },
            match_count: 0,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        })
    }

    async fn delete_smart_group(
        &self,
        _user_id: &str,
        _smart_group_id: Uuid,
    ) -> Result<(), KbError> {
        Err(KbError::NotFound)
    }

    async fn run_smart_group(
        &self,
        _user_id: &str,
        _smart_group_id: Uuid,
        _limit: Option<i64>,
        _cursor: Option<&str>,
    ) -> Result<KbSmartGroupRunResult, KbError> {
        Err(KbError::NotFound)
    }
}

#[tokio::test]
async fn service_enforces_canonical_uri_clamping_and_owner_isolation() {
    let svc = KbServiceImpl::new(FakeRepo::default());
    let created = svc
        .create_record(
            "macro|alice@rox.one",
            CreateKbRecordCommand {
                document_id: None,
                title: Some("Note".to_string()),
                file_name: None,
                file_type: Some("md".to_string()),
                content: Some("Hello world".to_string()),
                html: None,
                content_base64: None,
                raw_eml: None,
                subject: None,
                from: None,
                to: None,
                source_url: None,
                capture_source: Some(CaptureSource::QuickCapture),
                database_id: None,
                group_id: None,
                tags: vec![],
                embedding: None,
            },
        )
        .await
        .expect("capture succeeds");

    assert!(created.uri.starts_with("rox://kb/"));
    let fetched = svc
        .get_record("macro|alice@rox.one", &created.uri)
        .await
        .expect("owner reads by rox://kb/<id>");
    assert_eq!(fetched.id, created.id);

    let denied = svc
        .get_record("macro|bob@rox.one", &created.uri)
        .await
        .expect_err("cross-user lookup must return NotFound");
    assert!(matches!(denied, KbError::NotFound));

    let bad_uri = svc
        .get_record("macro|alice@rox.one", "x-devonthink-item://123")
        .await
        .expect_err("legacy URI must be rejected");
    assert!(matches!(bad_uri, KbError::BadRequest(_)));

    svc.search(
        "macro|alice@rox.one",
        KbSearchQuery {
            limit: Some(500),
            ..Default::default()
        },
    )
    .await
    .expect("clamped search succeeds");

    // Inline `tag:` token parsing (#23) including quoted/Unicode tags + tag batch limit (#13)
    svc.search(
        "macro|alice@rox.one",
        KbSearchQuery {
            query: Some("tag:Research tag:\"Q3 Plan\" tag:\"🎉\" hnsw".into()),
            limit: Some(10),
            ..Default::default()
        },
    )
    .await
    .expect("tag: search parses tag_names and strips token");

    // Multi-byte UTF-8 boundaries at byte 3 and 4 must not panic
    svc.search(
        "macro|alice@rox.one",
        KbSearchQuery {
            query: Some("café 日本語 tag:\"café\"".into()),
            limit: Some(10),
            ..Default::default()
        },
    )
    .await
    .expect("multi-byte UTF-8 search tokens must not panic");

    let excessive_inline_tags = (0..65)
        .map(|i| format!("tag:t{i}"))
        .collect::<Vec<_>>()
        .join(" ");
    let inline_tag_err = svc
        .search(
            "macro|alice@rox.one",
            KbSearchQuery {
                query: Some(excessive_inline_tags),
                ..Default::default()
            },
        )
        .await
        .expect_err("excessive inline tag: filters must be rejected");
    assert!(matches!(inline_tag_err, KbError::BadRequest(_)));

    // Reject non-finite query embedding
    let mut bad_vec = vec![0.0_f32; 1536];
    bad_vec[0] = f32::NAN;
    let nan_err = svc
        .search(
            "macro|alice@rox.one",
            KbSearchQuery {
                query_embedding: Some(bad_vec),
                ..Default::default()
            },
        )
        .await
        .expect_err("NaN embedding must be rejected");
    assert!(matches!(nan_err, KbError::BadRequest(_)));

    // Reject excessive tag batch (#97)
    let too_many_tags = (0..65).map(|i| format!("tag-{i}")).collect();
    let tag_err = svc
        .update_record_tags(
            "macro|alice@rox.one",
            &created.id,
            UpdateKbRecordTagsCommand {
                add: too_many_tags,
                ..Default::default()
            },
        )
        .await
        .expect_err("tag batch > MAX_KB_TAG_BATCH must be rejected");
    assert!(matches!(tag_err, KbError::BadRequest(_)));
}

#[tokio::test]
async fn smart_group_and_search_predicates_normalize_tokens_and_enforce_tag_batch_caps() {
    let svc = KbServiceImpl::new(FakeRepo::default());

    let sg = svc
        .create_smart_group(
            "macro|alice@rox.one",
            CreateKbSmartGroupCommand {
                name: "  Research Papers  ".to_string(),
                predicate: KbSmartGroupPredicate {
                    query: Some("kb:hnsw tag:Research tag:\"Q3 Plan\" tag:research".into()),
                    file_types: vec![" .PDF ".into(), "md".into(), "  ".into()],
                    tag_names: vec!["Existing".into()],
                    ..Default::default()
                },
                sort: Default::default(),
                sort_direction: Default::default(),
                limit: Some(250),
                shared_team_id: None,
            },
        )
        .await
        .expect("smart group creation succeeds");

    assert_eq!(sg.name, "Research Papers");
    assert_eq!(sg.config.limit, MAX_KB_LIMIT);
    assert_eq!(sg.config.predicate.query.as_deref(), Some("hnsw"));
    assert_eq!(sg.config.predicate.file_types, vec!["pdf", "md"]);
    assert_eq!(
        sg.config.predicate.tag_names,
        vec!["Existing", "research", "q3 plan"]
    );

    let updated = svc
        .update_smart_group(
            "macro|alice@rox.one",
            sg.id,
            UpdateKbSmartGroupCommand {
                predicate: Some(KbSmartGroupPredicate {
                    query: Some("tag:UpdatedOnly".into()),
                    file_types: vec![".EML".into()],
                    ..Default::default()
                }),
                ..Default::default()
            },
        )
        .await
        .expect("smart group update succeeds");

    assert_eq!(updated.config.predicate.query, None);
    assert_eq!(updated.config.predicate.file_types, vec!["eml"]);
    assert_eq!(updated.config.predicate.tag_names, vec!["updatedonly"]);

    let too_many_option_ids: Vec<Uuid> = (0..(MAX_KB_TAG_BATCH + 1))
        .map(|_| Uuid::now_v7())
        .collect();

    let search_opt_err = svc
        .search(
            "macro|alice@rox.one",
            KbSearchQuery {
                tag_option_ids: too_many_option_ids.clone(),
                ..Default::default()
            },
        )
        .await
        .expect_err("search with > MAX_KB_TAG_BATCH tag_option_ids must fail");
    assert!(matches!(search_opt_err, KbError::BadRequest(_)));

    let create_sg_err = svc
        .create_smart_group(
            "macro|alice@rox.one",
            CreateKbSmartGroupCommand {
                name: "Too Many Tags".into(),
                predicate: KbSmartGroupPredicate {
                    tag_option_ids: too_many_option_ids,
                    ..Default::default()
                },
                sort: Default::default(),
                sort_direction: Default::default(),
                limit: None,
                shared_team_id: None,
            },
        )
        .await
        .expect_err("create_smart_group with > MAX_KB_TAG_BATCH tag_option_ids must fail");
    assert!(matches!(create_sg_err, KbError::BadRequest(_)));

    let excessive_inline = (0..(MAX_KB_TAG_BATCH + 1))
        .map(|i| format!("tag:sg{i}"))
        .collect::<Vec<_>>()
        .join(" ");
    let update_sg_err = svc
        .update_smart_group(
            "macro|alice@rox.one",
            sg.id,
            UpdateKbSmartGroupCommand {
                predicate: Some(KbSmartGroupPredicate {
                    query: Some(excessive_inline),
                    ..Default::default()
                }),
                ..Default::default()
            },
        )
        .await
        .expect_err("update_smart_group with > MAX_KB_TAG_BATCH inline tags must fail");
    assert!(matches!(update_sg_err, KbError::BadRequest(_)));
}

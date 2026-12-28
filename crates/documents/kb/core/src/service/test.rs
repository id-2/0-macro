use std::sync::{Arc, Mutex};

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};
use chrono::Utc;
use uuid::Uuid;

use super::*;
use crate::{
    classify::{
        ClassifyCandidateGroup, ClassifyInput, ClassifyPeerRecord, SmartRuleEvalCandidate,
        record_matches_smart_rule_filter,
    },
    models::{
        CaptureSource, CreateKbReplicantCommand, CreateKbSmartRuleCommand, ExtractedPayload,
        InboxState, KbDatabase, KbGroup, KbRecordBlobMeta, KbRecordDetail, KbRecordSummary,
        KbSmartGroup, KbSmartGroupConfig, KbSmartGroupRunResult, KbSmartRule, KbSmartRuleAction,
        KbSmartRuleRun, KbSmartRuleRunResult, KbSmartRuleTrigger, KbTagCount,
        KbTriggeredSmartRules, UpdateKbSmartRuleCommand, kb_record_uri,
    },
    ports::{
        InMemoryKbBlobStore, InMemoryKbRoutineRunner, KbEmbedder, KbFolderCreated, KbFolderEvents,
        NoopKbEmbedder,
    },
};

#[derive(Clone)]
struct StoredFakeRecord {
    owner: String,
    detail: KbRecordDetail,
    embedding: Option<Vec<f32>>,
}

#[derive(Default, Clone)]
struct FakeRepo {
    records: Arc<Mutex<Vec<StoredFakeRecord>>>,
    groups: Arc<Mutex<Vec<KbGroup>>>,
    rules: Arc<Mutex<Vec<KbSmartRule>>>,
    last_search_embedding: Arc<Mutex<Option<Vec<f32>>>>,
    triggers_fail: Arc<Mutex<bool>>,
    inboxes: Arc<Mutex<Vec<String>>>,
}

#[derive(Default)]
struct RecordedFolders(Mutex<Vec<KbFolderCreated>>);

impl KbFolderEvents for RecordedFolders {
    fn folder_created(&self, folder: KbFolderCreated) {
        self.0.lock().unwrap().push(folder);
    }
}

fn inbox_of(user_id: &str) -> KbDatabase {
    KbDatabase {
        id: Uuid::nil(),
        user_id: user_id.to_string(),
        team_id: None,
        root_project_id: "proj-root".to_string(),
        name: "Inbox".to_string(),
        description: String::new(),
        is_default_inbox: true,
        created_at: Utc::now(),
        updated_at: Utc::now(),
    }
}

impl FakeRepo {
    fn apply_rule_to_record(rec: &mut StoredFakeRecord, rule: &KbSmartRule) -> bool {
        let tag_names: Vec<String> = rec.detail.tags.iter().map(|t| t.name.clone()).collect();
        let candidate = SmartRuleEvalCandidate {
            name: &rec.detail.name,
            file_type: &rec.detail.file_type,
            inbox_state: rec.detail.inbox_state,
            extracted_text: &rec.detail.extracted_text,
            source_url: rec.detail.source_url.as_deref(),
            tag_names: &tag_names,
        };
        if !record_matches_smart_rule_filter(&rule.filter_query, &candidate) {
            return false;
        }
        let mut modified = false;
        for action in &rule.actions {
            match action {
                KbSmartRuleAction::AddTags { tags } => {
                    for tag in tags {
                        if !rec
                            .detail
                            .tags
                            .iter()
                            .any(|existing| existing.name.eq_ignore_ascii_case(tag))
                        {
                            rec.detail.tags.push(KbTag {
                                option_id: Uuid::now_v7(),
                                name: tag.clone(),
                                color: Some("#6366F1".to_string()),
                            });
                            modified = true;
                        }
                    }
                }
                KbSmartRuleAction::ReplicateToGroup { group_id } => {
                    if rec.detail.group_id.as_deref() != Some(group_id.as_str())
                        && !rec.detail.replicant_group_ids.contains(group_id)
                    {
                        rec.detail.replicant_group_ids.push(group_id.clone());
                        rec.detail.is_replicant = true;
                        modified = true;
                    }
                }
                KbSmartRuleAction::MoveToGroup { group_id } => {
                    if rec.detail.group_id.as_deref() != Some(group_id.as_str()) {
                        rec.detail.group_id = Some(group_id.clone());
                        rec.detail.inbox_state = InboxState::Filed;
                        rec.detail.replicant_group_ids.retain(|gid| gid != group_id);
                        rec.detail.is_replicant = !rec.detail.replicant_group_ids.is_empty();
                        modified = true;
                    }
                }
                KbSmartRuleAction::RunRoutine { .. } => {}
            }
        }
        modified
    }
}

impl KbRepository for FakeRepo {
    async fn bootstrap(&self, user_id: &str) -> Result<KbBootstrapResponse, KbError> {
        Ok(KbBootstrapResponse {
            default_database_id: Uuid::nil(),
            inbox_count: 0,
            databases: vec![inbox_of(user_id)],
            groups: self.groups.lock().unwrap().clone(),
            smart_groups: vec![],
        })
    }

    async fn ensure_default_inbox(&self, user_id: &str) -> Result<Option<KbDatabase>, KbError> {
        let mut inboxes = self.inboxes.lock().unwrap();
        if inboxes.iter().any(|owner| owner == user_id) {
            return Ok(None);
        }
        inboxes.push(user_id.to_owned());
        Ok(Some(inbox_of(user_id)))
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
        let group = KbGroup {
            project_id: format!("grp-{}", Uuid::now_v7()),
            kb_database_id: cmd.database_id,
            parent_project_id: cmd.parent_group_id.clone(),
            name: cmd.name.clone(),
            is_inbox_group: false,
            icon: cmd.icon.clone(),
            record_count: 0,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        self.groups.lock().unwrap().push(group.clone());
        Ok(group)
    }

    async fn create_record(
        &self,
        user_id: &str,
        cmd: &CreateKbRecordCommand,
        extracted: &ExtractedPayload,
    ) -> Result<KbRecordSummary, KbError> {
        let id = Uuid::now_v7().to_string();
        let now = Utc::now();
        let initial_tags: Vec<KbTag> = cmd
            .tags
            .iter()
            .map(|name| KbTag {
                option_id: Uuid::now_v7(),
                name: name.clone(),
                color: Some("#10B981".to_string()),
            })
            .collect();
        let inbox_state = if cmd.group_id.is_some() {
            InboxState::Filed
        } else {
            InboxState::Inbox
        };
        let summary = KbRecordSummary {
            id: id.clone(),
            uri: kb_record_uri(&id),
            kb_database_id: cmd.database_id.unwrap_or_else(Uuid::nil),
            group_id: cmd.group_id.clone(),
            group_name: None,
            replicant_group_ids: vec![],
            is_replicant: false,
            name: extracted.name.clone(),
            file_type: extracted.file_type.clone(),
            mime_type: Some(extracted.mime_type.clone()),
            uploaded: extracted.uploaded,
            content_location: extracted.content_location.clone(),
            inbox_state,
            capture_source: cmd.capture_source.unwrap_or(CaptureSource::Upload),
            source_url: cmd.source_url.clone(),
            byte_size: extracted.byte_size,
            snippet: extracted.snippet.clone(),
            rank: 1.0,
            tags: initial_tags.clone(),
            created_at: now,
            updated_at: now,
        };
        let detail = KbRecordDetail {
            id: id.clone(),
            uri: summary.uri.clone(),
            kb_database_id: summary.kb_database_id,
            group_id: summary.group_id.clone(),
            group_name: None,
            replicant_group_ids: vec![],
            is_replicant: false,
            name: summary.name.clone(),
            file_type: summary.file_type.clone(),
            mime_type: summary.mime_type.clone(),
            uploaded: summary.uploaded,
            content_location: summary.content_location.clone(),
            inbox_state: summary.inbox_state,
            capture_source: summary.capture_source,
            source_url: summary.source_url.clone(),
            source_object_id: cmd.source_object_id,
            source_meta: extracted.source_meta.clone(),
            eml_headers: None,
            byte_size: summary.byte_size,
            content_sha256: Some(extracted.content_sha256.clone()),
            extracted_text: extracted.extracted_text.clone(),
            tags: initial_tags,
            inbound_links: vec![],
            outbound_links: vec![],
            see_also: vec![],
            created_at: now,
            updated_at: now,
        };
        self.records.lock().unwrap().push(StoredFakeRecord {
            owner: user_id.to_string(),
            detail,
            embedding: cmd.embedding.clone(),
        });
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
            .find(|r| r.owner == user_id && r.detail.id == document_id)
            .map(|r| r.detail.clone())
            .ok_or(KbError::NotFound)
    }

    async fn get_record_blob_meta(
        &self,
        user_id: &str,
        document_id: &str,
    ) -> Result<KbRecordBlobMeta, KbError> {
        let guard = self.records.lock().unwrap();
        let rec = guard
            .iter()
            .find(|r| r.owner == user_id && r.detail.id == document_id)
            .ok_or(KbError::NotFound)?;
        Ok(KbRecordBlobMeta {
            document_id: rec.detail.id.clone(),
            file_name: rec.detail.name.clone(),
            file_type: rec.detail.file_type.clone(),
            mime_type: rec
                .detail
                .mime_type
                .clone()
                .unwrap_or_else(|| "application/octet-stream".to_string()),
            content_location: rec.detail.content_location.clone(),
            content_sha256: rec.detail.content_sha256.clone(),
        })
    }

    async fn update_record(
        &self,
        user_id: &str,
        document_id: &str,
        cmd: &UpdateKbRecordCommand,
        _mentioned_document_ids: Option<&[String]>,
        embedding: Option<&[f32]>,
        content_location: Option<&str>,
    ) -> Result<KbRecordDetail, KbError> {
        let mut guard = self.records.lock().unwrap();
        let rec = guard
            .iter_mut()
            .find(|r| r.owner == user_id && r.detail.id == document_id)
            .ok_or(KbError::NotFound)?;
        if let Some(name) = &cmd.name {
            rec.detail.name = name.clone();
        }
        if cmd.clear_group {
            rec.detail.group_id = None;
            rec.detail.inbox_state = InboxState::Inbox;
        } else if let Some(gid) = &cmd.group_id {
            rec.detail.group_id = Some(gid.clone());
            rec.detail.inbox_state = InboxState::Filed;
            rec.detail.replicant_group_ids.retain(|g| g != gid);
            rec.detail.is_replicant = !rec.detail.replicant_group_ids.is_empty();
        }
        if let Some(state) = cmd.inbox_state {
            rec.detail.inbox_state = state;
        }
        if let Some(content) = &cmd.content {
            rec.detail.extracted_text = content.clone();
            rec.detail.byte_size = content.len() as i64;
        }
        if let Some(loc) = content_location {
            rec.detail.content_location = Some(loc.to_string());
            rec.detail.uploaded = true;
        }
        if let Some(emb) = embedding {
            rec.embedding = Some(emb.to_vec());
        }
        Ok(rec.detail.clone())
    }

    async fn update_record_tags(
        &self,
        user_id: &str,
        document_id: &str,
        cmd: &UpdateKbRecordTagsCommand,
    ) -> Result<Vec<KbTag>, KbError> {
        let mut guard = self.records.lock().unwrap();
        let Some(rec) = guard
            .iter_mut()
            .find(|r| r.owner == user_id && r.detail.id == document_id)
        else {
            return Ok(vec![]);
        };
        rec.detail.tags.retain(|t| {
            !cmd.remove
                .iter()
                .any(|rem| rem.eq_ignore_ascii_case(&t.name))
        });
        for add in &cmd.add {
            if !rec
                .detail
                .tags
                .iter()
                .any(|t| t.name.eq_ignore_ascii_case(add))
            {
                rec.detail.tags.push(KbTag {
                    option_id: Uuid::now_v7(),
                    name: add.clone(),
                    color: Some("#0EA5E9".to_string()),
                });
            }
        }
        Ok(rec.detail.tags.clone())
    }

    async fn add_replicant(
        &self,
        user_id: &str,
        document_id: &str,
        group_id: &str,
    ) -> Result<KbRecordDetail, KbError> {
        let mut guard = self.records.lock().unwrap();
        let rec = guard
            .iter_mut()
            .find(|r| r.owner == user_id && r.detail.id == document_id)
            .ok_or(KbError::NotFound)?;
        if rec.detail.group_id.as_deref() != Some(group_id)
            && !rec.detail.replicant_group_ids.iter().any(|g| g == group_id)
        {
            rec.detail.replicant_group_ids.push(group_id.to_string());
            rec.detail.is_replicant = true;
        }
        Ok(rec.detail.clone())
    }

    async fn remove_replicant(
        &self,
        user_id: &str,
        document_id: &str,
        group_id: &str,
    ) -> Result<KbRecordDetail, KbError> {
        let mut guard = self.records.lock().unwrap();
        let rec = guard
            .iter_mut()
            .find(|r| r.owner == user_id && r.detail.id == document_id)
            .ok_or(KbError::NotFound)?;
        rec.detail.replicant_group_ids.retain(|g| g != group_id);
        rec.detail.is_replicant = !rec.detail.replicant_group_ids.is_empty();
        Ok(rec.detail.clone())
    }

    async fn load_classify_input(
        &self,
        user_id: &str,
        document_id: &str,
    ) -> Result<ClassifyInput, KbError> {
        let records = self.records.lock().unwrap();
        let target = records
            .iter()
            .find(|r| r.owner == user_id && r.detail.id == document_id)
            .ok_or(KbError::NotFound)?;
        let db_id = target.detail.kb_database_id;
        let groups = self.groups.lock().unwrap();
        let candidate_groups: Vec<ClassifyCandidateGroup> = groups
            .iter()
            .filter(|g| g.kb_database_id == db_id && !g.is_inbox_group)
            .map(|g| ClassifyCandidateGroup {
                group_id: g.project_id.clone(),
                group_name: g.name.clone(),
            })
            .collect();
        let mut known_tags = Vec::new();
        let mut peer_records = Vec::new();
        for r in records
            .iter()
            .filter(|r| r.owner == user_id && r.detail.kb_database_id == db_id)
        {
            for tag in &r.detail.tags {
                if !known_tags
                    .iter()
                    .any(|kt: &KbTag| kt.name.eq_ignore_ascii_case(&tag.name))
                {
                    known_tags.push(tag.clone());
                }
            }
            if r.detail.id == document_id {
                continue;
            }
            let mut gids: Vec<String> = r.detail.group_id.clone().into_iter().collect();
            gids.extend(r.detail.replicant_group_ids.iter().cloned());
            peer_records.push(ClassifyPeerRecord {
                id: r.detail.id.clone(),
                name: r.detail.name.clone(),
                extracted_text: r.detail.extracted_text.clone(),
                group_ids: gids,
                tags: r.detail.tags.clone(),
                embedding: r.embedding.clone(),
            });
        }
        Ok(ClassifyInput {
            record_id: target.detail.id.clone(),
            name: target.detail.name.clone(),
            extracted_text: target.detail.extracted_text.clone(),
            current_primary_group_id: target.detail.group_id.clone(),
            current_replicant_group_ids: target.detail.replicant_group_ids.clone(),
            current_tags: target.detail.tags.clone(),
            embedding: target.embedding.clone(),
            candidate_groups,
            peer_records,
            known_tags,
        })
    }

    async fn list_tags(
        &self,
        user_id: &str,
        database_id: Option<Uuid>,
    ) -> Result<Vec<KbTagCount>, KbError> {
        let records = self.records.lock().unwrap();
        let mut counts: std::collections::HashMap<String, KbTagCount> =
            std::collections::HashMap::new();
        for r in records.iter().filter(|r| r.owner == user_id) {
            if let Some(db_id) = database_id
                && r.detail.kb_database_id != db_id
            {
                continue;
            }
            for tag in &r.detail.tags {
                let key = tag.name.to_lowercase();
                let entry = counts.entry(key).or_insert_with(|| KbTagCount {
                    option_id: tag.option_id,
                    name: tag.name.clone(),
                    color: tag.color.clone(),
                    record_count: 0,
                });
                entry.record_count += 1;
            }
        }
        let mut out: Vec<KbTagCount> = counts.into_values().collect();
        out.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(out)
    }

    async fn search(
        &self,
        user_id: &str,
        query: &KbSearchQuery,
    ) -> Result<KbSearchResult, KbError> {
        let clamped = query.limit.expect("search service always clamps limit");
        assert!((1..=MAX_KB_LIMIT).contains(&clamped));
        if query.query.is_none()
            && query.tag_names.is_empty()
            && query.group_id.is_none()
            && query.limit.is_some_and(|l| l == MAX_KB_LIMIT)
        {
            assert_eq!(clamped, MAX_KB_LIMIT);
        }
        if query.tag_names.iter().any(|t| t == "research") {
            assert_eq!(query.query.as_deref(), Some("hnsw"));
            assert!(query.tag_names.iter().any(|t| t == "q3 plan"));
            assert!(query.tag_names.iter().any(|t| t == "🎉"));
        }
        *self.last_search_embedding.lock().unwrap() = query.query_embedding.clone();

        let records = self.records.lock().unwrap();
        let mut items = Vec::new();
        for r in records.iter().filter(|r| r.owner == user_id) {
            if let Some(gid) = &query.group_id {
                let in_group = r.detail.group_id.as_deref() == Some(gid.as_str())
                    || r.detail.replicant_group_ids.iter().any(|g| g == gid);
                if !in_group {
                    continue;
                }
            }
            items.push(summary_from_detail(r.detail.clone()));
        }
        let total_count = items.len() as i64;
        Ok(KbSearchResult {
            items,
            total_count,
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

    async fn list_smart_rules(
        &self,
        user_id: &str,
        database_id: Uuid,
    ) -> Result<Vec<KbSmartRule>, KbError> {
        Ok(self
            .rules
            .lock()
            .unwrap()
            .iter()
            .filter(|r| r.created_by == user_id && r.database_id == database_id)
            .cloned()
            .collect())
    }

    async fn create_smart_rule(
        &self,
        user_id: &str,
        cmd: &CreateKbSmartRuleCommand,
    ) -> Result<KbSmartRule, KbError> {
        let now = Utc::now();
        let rule = KbSmartRule {
            id: Uuid::now_v7(),
            database_id: cmd.database_id,
            name: cmd.name.clone(),
            enabled: cmd.enabled,
            trigger_kind: cmd.trigger_kind,
            schedule_interval_minutes: cmd.schedule_interval_minutes,
            next_run_at: cmd
                .schedule_interval_minutes
                .map(|minutes| now + chrono::Duration::minutes(i64::from(minutes))),
            last_run_at: None,
            filter_query: cmd.filter_query.clone(),
            actions: cmd.actions.clone(),
            created_by: user_id.to_string(),
            created_at: now,
            updated_at: now,
        };
        self.rules.lock().unwrap().push(rule.clone());
        Ok(rule)
    }

    async fn update_smart_rule(
        &self,
        user_id: &str,
        rule_id: Uuid,
        cmd: &UpdateKbSmartRuleCommand,
    ) -> Result<KbSmartRule, KbError> {
        let mut rules = self.rules.lock().unwrap();
        let rule = rules
            .iter_mut()
            .find(|r| r.id == rule_id && r.created_by == user_id)
            .ok_or(KbError::NotFound)?;
        if let Some(name) = &cmd.name {
            rule.name = name.clone();
        }
        if let Some(enabled) = cmd.enabled {
            rule.enabled = enabled;
        }
        if let Some(trigger) = cmd.trigger_kind {
            rule.trigger_kind = trigger;
        }
        if let Some(fq) = &cmd.filter_query {
            rule.filter_query = fq.clone();
        }
        if let Some(actions) = &cmd.actions {
            rule.actions = actions.clone();
        }
        rule.updated_at = Utc::now();
        Ok(rule.clone())
    }

    async fn delete_smart_rule(&self, user_id: &str, rule_id: Uuid) -> Result<(), KbError> {
        let mut rules = self.rules.lock().unwrap();
        let before = rules.len();
        rules.retain(|r| !(r.id == rule_id && r.created_by == user_id));
        if rules.len() == before {
            return Err(KbError::NotFound);
        }
        Ok(())
    }

    async fn run_smart_rule(&self, _: &str, rule_id: Uuid) -> Result<KbSmartRuleRun, KbError> {
        let rule = self
            .rules
            .lock()
            .unwrap()
            .iter()
            .find(|r| r.id == rule_id)
            .cloned()
            .ok_or(KbError::NotFound)?;
        let mut records = self.records.lock().unwrap();
        let mut matched_count = 0_i64;
        let mut modified_record_ids = Vec::new();
        for rec in records
            .iter_mut()
            .filter(|r| r.detail.kb_database_id == rule.database_id)
        {
            let tag_names: Vec<String> = rec.detail.tags.iter().map(|t| t.name.clone()).collect();
            let candidate = SmartRuleEvalCandidate {
                name: &rec.detail.name,
                file_type: &rec.detail.file_type,
                inbox_state: rec.detail.inbox_state,
                extracted_text: &rec.detail.extracted_text,
                source_url: rec.detail.source_url.as_deref(),
                tag_names: &tag_names,
            };
            if record_matches_smart_rule_filter(&rule.filter_query, &candidate) {
                matched_count += 1;
                if Self::apply_rule_to_record(rec, &rule) {
                    modified_record_ids.push(rec.detail.id.clone());
                }
            }
        }
        Ok(KbSmartRuleRun {
            error: None,
            result: KbSmartRuleRunResult {
                rule,
                matched_count,
                modified_record_ids,
                started_routine_ids: Vec::new(),
                failed_routine_ids: Vec::new(),
            },
        })
    }

    async fn can_edit_database(&self, _: &str, _: Uuid) -> Result<bool, KbError> {
        Ok(true)
    }

    async fn claim_due_scheduled_smart_rules(
        &self,
        limit: i64,
    ) -> Result<Vec<(Uuid, String)>, KbError> {
        let now = Utc::now();
        let mut rules = self.rules.lock().unwrap();
        let mut claimed = Vec::new();
        for rule in rules.iter_mut().filter(|r| {
            r.enabled
                && r.trigger_kind == KbSmartRuleTrigger::Scheduled
                && r.next_run_at.is_some_and(|at| at <= now)
        }) {
            if claimed.len() as i64 == limit {
                break;
            }
            let minutes = rule.schedule_interval_minutes.unwrap_or_default();
            rule.last_run_at = Some(now);
            rule.next_run_at = Some(now + chrono::Duration::minutes(i64::from(minutes)));
            claimed.push((rule.id, rule.created_by.clone()));
        }
        Ok(claimed)
    }

    async fn evaluate_triggered_smart_rules(
        &self,
        user_id: &str,
        document_id: &str,
        trigger: KbSmartRuleTrigger,
    ) -> Result<KbTriggeredSmartRules, KbError> {
        if *self.triggers_fail.lock().unwrap() {
            return Err(KbError::NotFound);
        }
        let rules = self.rules.lock().unwrap().clone();
        let mut records = self.records.lock().unwrap();
        let Some(rec) = records
            .iter_mut()
            .find(|r| r.owner == user_id && r.detail.id == document_id)
        else {
            return Ok(KbTriggeredSmartRules::default());
        };
        let rec_db_id = rec.detail.kb_database_id;
        let mut outcome = KbTriggeredSmartRules::default();
        for rule in rules
            .into_iter()
            .filter(|r| r.enabled && r.database_id == rec_db_id && r.trigger_kind == trigger)
        {
            let tag_names: Vec<String> = rec.detail.tags.iter().map(|t| t.name.clone()).collect();
            let matched = record_matches_smart_rule_filter(
                &rule.filter_query,
                &SmartRuleEvalCandidate {
                    name: &rec.detail.name,
                    file_type: &rec.detail.file_type,
                    inbox_state: rec.detail.inbox_state,
                    extracted_text: &rec.detail.extracted_text,
                    source_url: rec.detail.source_url.as_deref(),
                    tag_names: &tag_names,
                },
            );
            if !matched {
                continue;
            }
            if Self::apply_rule_to_record(rec, &rule) {
                outcome.modified = true;
            }
            outcome.matched_rules.push(rule);
        }
        Ok(outcome)
    }
}

#[derive(Clone)]
struct DeterministicEmbedder {
    online: bool,
}

impl KbEmbedder for DeterministicEmbedder {
    async fn embed(&self, input: &str) -> Result<Option<Vec<f32>>, KbError> {
        if !self.online {
            return Ok(None);
        }
        let lower = input.to_lowercase();
        let mut vec = vec![0.0_f32; KB_EMBEDDING_DIMS];
        if lower.contains("vector") || lower.contains("hnsw") || lower.contains("embedding") {
            vec[0] = 0.95;
            vec[1] = 0.31;
        } else if lower.contains("invoice") || lower.contains("billing") {
            vec[2] = 0.98;
            vec[3] = 0.20;
        } else {
            vec[4] = 1.0;
        }
        Ok(Some(vec))
    }
}

#[tokio::test]
async fn service_enforces_canonical_uri_clamping_and_owner_isolation() {
    let svc = KbServiceImpl::in_memory(FakeRepo::default());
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
                source_object_id: None,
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
    let svc = KbServiceImpl::in_memory(FakeRepo::default());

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

#[tokio::test]
async fn deduplicates_sha256_blobs_and_serves_raw_pdf_bytes_with_acl_isolation() {
    let repo = FakeRepo::default();
    let blob_store = InMemoryKbBlobStore::new();
    let svc = KbServiceImpl::with_adapters(
        repo,
        blob_store.clone(),
        NoopKbEmbedder,
        InMemoryKbRoutineRunner::default(),
    );

    let pdf_bytes = b"%PDF-1.4\n1 0 obj\nBT (Deduplicated Research PDF) Tj ET\n%%EOF";
    let b64 = BASE64_STANDARD.encode(pdf_bytes);

    let rec1 = svc
        .create_record(
            "macro|alice@rox.one",
            CreateKbRecordCommand {
                title: Some("first-copy.pdf".into()),
                file_type: Some("pdf".into()),
                content_base64: Some(b64.clone()),
                ..Default::default()
            },
        )
        .await
        .expect("first upload succeeds");

    let rec2 = svc
        .create_record(
            "macro|alice@rox.one",
            CreateKbRecordCommand {
                title: Some("second-copy.pdf".into()),
                file_type: Some("pdf".into()),
                content_base64: Some(b64),
                ..Default::default()
            },
        )
        .await
        .expect("second upload with identical bytes succeeds");

    assert!(rec1.uploaded);
    assert!(rec2.uploaded);
    assert_eq!(rec1.mime_type.as_deref(), Some("application/pdf"));
    assert_eq!(rec1.content_location, rec2.content_location);
    assert!(
        rec1.content_location
            .as_deref()
            .unwrap()
            .starts_with("kb/blobs/")
    );
    assert_eq!(blob_store.put_call_count(), 2);
    assert_eq!(blob_store.unique_blob_count(), 1);
    assert_eq!(blob_store.unique_write_count(), 1);

    let blob = svc
        .get_record_blob("macro|alice@rox.one", &rec1.id)
        .await
        .expect("owner fetches raw PDF blob");
    assert_eq!(blob.bytes, pdf_bytes);
    assert_eq!(blob.mime_type, "application/pdf");
    assert_eq!(blob.file_name, "first-copy.pdf");

    let cross_user = svc
        .get_record_blob("macro|bob@rox.one", &rec1.id)
        .await
        .expect_err("unauthorized user cannot read blob");
    assert!(matches!(cross_user, KbError::NotFound));
}

fn stored_embedding(repo: &FakeRepo, id: &str) -> Vec<f32> {
    let stored = repo.records.lock().unwrap();
    let entry = stored.iter().find(|r| r.detail.id == id).unwrap();
    entry.embedding.clone().unwrap()
}

#[tokio::test]
async fn wires_1536_dim_embedder_on_create_update_search_and_falls_back_when_offline() {
    let repo = FakeRepo::default();
    let svc_online = KbServiceImpl::with_adapters(
        repo.clone(),
        InMemoryKbBlobStore::new(),
        DeterministicEmbedder { online: true },
        InMemoryKbRoutineRunner::default(),
    );

    let rec = svc_online
        .create_record(
            "macro|alice@rox.one",
            CreateKbRecordCommand {
                title: Some("Vector Index Design".into()),
                content: Some("HNSW approximate nearest neighbor embedding index".into()),
                file_type: Some("md".into()),
                ..Default::default()
            },
        )
        .await
        .expect("record created with embedding");

    {
        let stored = repo.records.lock().unwrap();
        let entry = stored.iter().find(|r| r.detail.id == rec.id).unwrap();
        let emb = entry.embedding.as_ref().expect("1536-dim embedding stored");
        assert_eq!(emb.len(), 1536);
        assert!(emb[0] > 0.9);
    }

    // Update record re-embeds content into billing cluster
    svc_online
        .update_record(
            "macro|alice@rox.one",
            &rec.id,
            UpdateKbRecordCommand {
                name: Some("Invoice Ledger".into()),
                content: Some("Monthly billing invoice reconciliation".into()),
                ..Default::default()
            },
        )
        .await
        .expect("record updated and re-embedded");

    {
        let stored = repo.records.lock().unwrap();
        let entry = stored.iter().find(|r| r.detail.id == rec.id).unwrap();
        let emb = entry.embedding.as_ref().expect("updated embedding stored");
        assert!(emb[2] > 0.9);
    }

    // A rename keeps what the text says, and a text edit what the name says.
    svc_online
        .update_record(
            "macro|alice@rox.one",
            &rec.id,
            UpdateKbRecordCommand {
                name: Some("Ledger".into()),
                ..Default::default()
            },
        )
        .await
        .expect("record renamed");
    assert!(stored_embedding(&repo, &rec.id)[2] > 0.9);
    svc_online
        .update_record(
            "macro|alice@rox.one",
            &rec.id,
            UpdateKbRecordCommand {
                name: Some("Billing".into()),
                content: Some("March".into()),
                ..Default::default()
            },
        )
        .await
        .expect("record rewritten");
    svc_online
        .update_record(
            "macro|alice@rox.one",
            &rec.id,
            UpdateKbRecordCommand {
                content: Some("April".into()),
                ..Default::default()
            },
        )
        .await
        .expect("text edited");
    assert!(stored_embedding(&repo, &rec.id)[2] > 0.9);

    // Search wires query embedding when online
    svc_online
        .search(
            "macro|alice@rox.one",
            KbSearchQuery {
                query: Some("vector embedding architecture".into()),
                ..Default::default()
            },
        )
        .await
        .expect("hybrid search succeeds");
    assert_eq!(
        repo.last_search_embedding
            .lock()
            .unwrap()
            .as_ref()
            .map(Vec::len),
        Some(1536)
    );

    // Offline embedder degrades gracefully to lexical search (None query_embedding)
    let svc_offline = KbServiceImpl::with_adapters(
        repo.clone(),
        InMemoryKbBlobStore::new(),
        DeterministicEmbedder { online: false },
        InMemoryKbRoutineRunner::default(),
    );
    svc_offline
        .search(
            "macro|alice@rox.one",
            KbSearchQuery {
                query: Some("vector embedding architecture".into()),
                ..Default::default()
            },
        )
        .await
        .expect("lexical fallback search succeeds when embedder offline");
    assert!(repo.last_search_embedding.lock().unwrap().is_none());
}

#[tokio::test]
async fn replicants_classify_and_smart_rules_on_import_on_tag_and_manual_work_end_to_end() {
    let repo = FakeRepo::default();
    let svc = KbServiceImpl::with_adapters(
        repo.clone(),
        InMemoryKbBlobStore::new(),
        DeterministicEmbedder { online: true },
        InMemoryKbRoutineRunner::default(),
    );
    let user = "macro|alice@rox.one";

    let db = svc
        .create_database(
            user,
            CreateKbDatabaseCommand {
                name: "Engineering Vault".into(),
                description: String::new(),
                team_id: None,
            },
        )
        .await
        .unwrap();

    let arch_group = svc
        .create_group(
            user,
            CreateKbGroupCommand {
                database_id: db.id,
                parent_group_id: None,
                name: "Vector Architecture".into(),
                icon: None,
            },
        )
        .await
        .unwrap();

    let finance_group = svc
        .create_group(
            user,
            CreateKbGroupCommand {
                database_id: db.id,
                parent_group_id: None,
                name: "Finance Invoices".into(),
                icon: None,
            },
        )
        .await
        .unwrap();

    let review_group = svc
        .create_group(
            user,
            CreateKbGroupCommand {
                database_id: db.id,
                parent_group_id: Some(arch_group.project_id.clone()),
                name: "Architecture Reviews".into(),
                icon: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(
        review_group.parent_project_id.as_deref(),
        Some(arch_group.project_id.as_str())
    );

    // Seed a filed peer in Vector Architecture with tags `hnsw` and `architecture`
    let peer = svc
        .create_record(
            user,
            CreateKbRecordCommand {
                database_id: Some(db.id),
                group_id: Some(arch_group.project_id.clone()),
                title: Some("HNSW Vector Indexing Guide.md".into()),
                content: Some("Cosine vector similarity search with HNSW indexes".into()),
                tags: vec!["hnsw".into(), "architecture".into()],
                ..Default::default()
            },
        )
        .await
        .unwrap();

    // Replicate peer into review_group and verify multi-group search membership
    let replicated = svc
        .add_replicant(
            user,
            &peer.id,
            CreateKbReplicantCommand {
                group_id: review_group.project_id.clone(),
            },
        )
        .await
        .expect("add replicant succeeds");
    assert!(replicated.is_replicant);
    assert_eq!(
        replicated.replicant_group_ids,
        vec![review_group.project_id.clone()]
    );

    let in_primary = svc
        .search(
            user,
            KbSearchQuery {
                group_id: Some(arch_group.project_id.clone()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(in_primary.total_count, 1);

    let in_replicant = svc
        .search(
            user,
            KbSearchQuery {
                group_id: Some(review_group.project_id.clone()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(in_replicant.total_count, 1);

    let after_remove = svc
        .remove_replicant(user, &peer.id, &review_group.project_id)
        .await
        .expect("remove replicant succeeds");
    assert!(!after_remove.is_replicant);
    assert!(after_remove.replicant_group_ids.is_empty());

    // Classify an unfiled vector note -> top group should be Vector Architecture, top tags should include hnsw/architecture
    let unfiled_vec = svc
        .create_record(
            user,
            CreateKbRecordCommand {
                database_id: Some(db.id),
                title: Some("Embedding HNSW Benchmarks.md".into()),
                content: Some("Vector index recall and cosine similarity benchmarks".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();

    let classified = svc
        .classify_record(user, &unfiled_vec.id)
        .await
        .expect("classify succeeds");
    assert!(!classified.suggested_groups.is_empty());
    assert_eq!(
        classified.suggested_groups[0].group_id,
        arch_group.project_id
    );
    assert!(
        classified
            .suggested_tags
            .iter()
            .any(|t| t.name == "hnsw" || t.name == "architecture")
    );

    // Create `on_import` Smart Rule: PDF invoices -> add_tags `["invoice"]` + move_to_group `finance_group`
    let import_rule = svc
        .create_smart_rule(
            user,
            CreateKbSmartRuleCommand {
                database_id: db.id,
                name: "Auto-file PDF Invoices".into(),
                enabled: true,
                schedule_interval_minutes: None,
                trigger_kind: KbSmartRuleTrigger::OnImport,
                filter_query: "type:pdf invoice".into(),
                actions: vec![
                    KbSmartRuleAction::AddTags {
                        tags: vec!["invoice".into()],
                    },
                    KbSmartRuleAction::MoveToGroup {
                        group_id: finance_group.project_id.clone(),
                    },
                ],
            },
        )
        .await
        .expect("create on_import smart rule");

    // Create `on_tag` Smart Rule: tag:urgent -> replicate_to_group `review_group` + add_tags `["triaged"]`
    let _tag_rule = svc
        .create_smart_rule(
            user,
            CreateKbSmartRuleCommand {
                database_id: db.id,
                name: "Replicate Urgent Records".into(),
                enabled: true,
                schedule_interval_minutes: None,
                trigger_kind: KbSmartRuleTrigger::OnTag,
                filter_query: "tag:urgent".into(),
                actions: vec![
                    KbSmartRuleAction::ReplicateToGroup {
                        group_id: review_group.project_id.clone(),
                    },
                    KbSmartRuleAction::AddTags {
                        tags: vec!["triaged".into()],
                    },
                ],
            },
        )
        .await
        .expect("create on_tag smart rule");

    // Importing a matching PDF triggers `on_import` automatically!
    let imported_pdf = svc
        .create_record(
            user,
            CreateKbRecordCommand {
                database_id: Some(db.id),
                title: Some("vendor-invoice-2026.pdf".into()),
                file_type: Some("pdf".into()),
                content: Some("Vendor billing invoice statement".into()),
                ..Default::default()
            },
        )
        .await
        .expect("import pdf");
    assert_eq!(
        imported_pdf.group_id.as_deref(),
        Some(finance_group.project_id.as_str())
    );
    assert_eq!(imported_pdf.inbox_state, InboxState::Filed);
    assert!(imported_pdf.tags.iter().any(|t| t.name == "invoice"));

    // Adding `urgent` tag triggers `on_tag` automatically!
    let updated_tags = svc
        .update_record_tags(
            user,
            &imported_pdf.id,
            UpdateKbRecordTagsCommand {
                add: vec!["urgent".into()],
                ..Default::default()
            },
        )
        .await
        .expect("tag update");
    assert!(updated_tags.iter().any(|t| t.name == "urgent"));
    assert!(updated_tags.iter().any(|t| t.name == "triaged"));
    let detail_after_tag = svc.get_record(user, &imported_pdf.id).await.unwrap();
    assert!(
        detail_after_tag
            .replicant_group_ids
            .contains(&review_group.project_id)
    );

    // Manual Smart Rule run + database-wide tags listing
    let manual_rule = svc
        .create_smart_rule(
            user,
            CreateKbSmartRuleCommand {
                database_id: db.id,
                name: "Tag All Vector Notes".into(),
                enabled: true,
                schedule_interval_minutes: None,
                trigger_kind: KbSmartRuleTrigger::Manual,
                filter_query: "type:md vector".into(),
                actions: vec![KbSmartRuleAction::AddTags {
                    tags: vec!["vector-db".into()],
                }],
            },
        )
        .await
        .unwrap();
    let run_res = svc
        .run_smart_rule(user, manual_rule.id)
        .await
        .expect("manual smart rule execution");
    assert_eq!(run_res.matched_count, 2);
    assert_eq!(run_res.modified_record_ids.len(), 2);

    let db_tags = svc.list_tags(user, Some(db.id)).await.unwrap();
    assert!(
        db_tags
            .iter()
            .any(|t| t.name == "vector-db" && t.record_count == 2)
    );

    // List, update, and delete Smart Rule
    let rules_list = svc.list_smart_rules(user, db.id).await.unwrap();
    assert_eq!(rules_list.len(), 3);
    let toggled = svc
        .update_smart_rule(
            user,
            import_rule.id,
            UpdateKbSmartRuleCommand {
                enabled: Some(false),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert!(!toggled.enabled);
    svc.delete_smart_rule(user, manual_rule.id).await.unwrap();
    assert_eq!(svc.list_smart_rules(user, db.id).await.unwrap().len(), 2);
}

fn tag_rule(
    database_id: Uuid,
    trigger: KbSmartRuleTrigger,
    interval: Option<i32>,
) -> CreateKbSmartRuleCommand {
    CreateKbSmartRuleCommand {
        database_id,
        name: "Tag vector notes".into(),
        enabled: true,
        trigger_kind: trigger,
        schedule_interval_minutes: interval,
        filter_query: "vector".into(),
        actions: vec![KbSmartRuleAction::AddTags {
            tags: vec!["vector-db".into()],
        }],
    }
}

#[tokio::test]
async fn smart_rule_schedules_need_an_interval_only_on_scheduled_rules() {
    let svc = KbServiceImpl::in_memory(FakeRepo::default());
    let user = "macro|alice@rox.one";
    let db = Uuid::now_v7();

    for (trigger, interval) in [
        (KbSmartRuleTrigger::Scheduled, None),
        (KbSmartRuleTrigger::Scheduled, Some(5)),
        (KbSmartRuleTrigger::Scheduled, Some(43_201)),
        (KbSmartRuleTrigger::Manual, Some(60)),
    ] {
        let err = svc
            .create_smart_rule(user, tag_rule(db, trigger, interval))
            .await
            .unwrap_err();
        assert!(
            matches!(err, KbError::BadRequest(_)),
            "{trigger:?} {interval:?}"
        );
    }

    let rule = svc
        .create_smart_rule(user, tag_rule(db, KbSmartRuleTrigger::Scheduled, Some(60)))
        .await
        .unwrap();
    assert_eq!(rule.schedule_interval_minutes, Some(60));
    assert!(rule.next_run_at.is_some_and(|at| at > Utc::now()));
}

#[tokio::test]
async fn due_scheduled_smart_rules_run_once_per_interval_as_their_creator() {
    let repo = FakeRepo::default();
    let svc = KbServiceImpl::in_memory(repo.clone());
    let user = "macro|alice@rox.one";
    let db = svc
        .create_database(
            user,
            CreateKbDatabaseCommand {
                name: "Notes".into(),
                description: String::new(),
                team_id: None,
            },
        )
        .await
        .unwrap();
    let note = svc
        .create_record(
            user,
            CreateKbRecordCommand {
                database_id: Some(db.id),
                title: Some("Vector index.md".into()),
                content: Some("vector recall notes".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let rule = svc
        .create_smart_rule(
            user,
            tag_rule(db.id, KbSmartRuleTrigger::Scheduled, Some(15)),
        )
        .await
        .unwrap();

    assert_eq!(svc.run_due_scheduled_smart_rules().await.unwrap(), 0);
    let before = svc.get_record(user, &note.id).await.unwrap();
    assert!(before.tags.iter().all(|t| t.name != "vector-db"));

    repo.rules
        .lock()
        .unwrap()
        .iter_mut()
        .find(|r| r.id == rule.id)
        .unwrap()
        .next_run_at = Some(Utc::now() - chrono::Duration::minutes(1));

    assert_eq!(svc.run_due_scheduled_smart_rules().await.unwrap(), 1);
    let after = svc.get_record(user, &note.id).await.unwrap();
    assert!(after.tags.iter().any(|t| t.name == "vector-db"));
    assert_eq!(svc.run_due_scheduled_smart_rules().await.unwrap(), 0);
}

fn routine_rule(
    database_id: Uuid,
    trigger: KbSmartRuleTrigger,
    filter_query: &str,
    routine_id: Uuid,
) -> CreateKbSmartRuleCommand {
    CreateKbSmartRuleCommand {
        database_id,
        name: "Start digest routine".into(),
        enabled: true,
        trigger_kind: trigger,
        schedule_interval_minutes: None,
        filter_query: filter_query.into(),
        actions: vec![KbSmartRuleAction::RunRoutine { routine_id }],
    }
}

#[derive(Clone)]
struct RejectingRoutineRunner;

impl KbRoutineRunner for RejectingRoutineRunner {
    async fn run_routine(&self, _owner: &str, _routine_id: Uuid) -> Result<(), KbError> {
        Err(KbError::Internal(anyhow::anyhow!("routine is paused")))
    }
}

#[tokio::test]
async fn run_routine_actions_start_once_per_matching_rule_run_as_the_creator() {
    let svc = KbServiceImpl::in_memory(FakeRepo::default());
    let user = "macro|alice@rox.one";
    let db = svc
        .create_database(
            user,
            CreateKbDatabaseCommand {
                name: "Notes".into(),
                description: String::new(),
                team_id: None,
            },
        )
        .await
        .unwrap();
    let import_routine = Uuid::now_v7();
    svc.create_smart_rule(
        user,
        routine_rule(
            db.id,
            KbSmartRuleTrigger::OnImport,
            "invoice",
            import_routine,
        ),
    )
    .await
    .unwrap();

    // Nil routine IDs are rejected before the rule is stored.
    let err = svc
        .create_smart_rule(
            user,
            routine_rule(db.id, KbSmartRuleTrigger::Manual, "", Uuid::nil()),
        )
        .await
        .unwrap_err();
    assert!(matches!(err, KbError::BadRequest(_)));

    for (title, content) in [
        ("Invoice March.md", "invoice for march"),
        ("Invoice April.md", "invoice for april"),
        ("Recipe.md", "pancakes"),
    ] {
        svc.create_record(
            user,
            CreateKbRecordCommand {
                database_id: Some(db.id),
                title: Some(title.into()),
                content: Some(content.into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    }
    // One start per matching import, none for the record the filter skips.
    assert_eq!(
        svc.routine_runner.started(),
        vec![(user.to_owned(), import_routine); 2]
    );

    let manual_routine = Uuid::now_v7();
    let manual = svc
        .create_smart_rule(
            user,
            routine_rule(db.id, KbSmartRuleTrigger::Manual, "invoice", manual_routine),
        )
        .await
        .unwrap();
    let run = svc.run_smart_rule(user, manual.id).await.unwrap();
    assert_eq!(run.matched_count, 2);
    assert!(run.modified_record_ids.is_empty());
    assert_eq!(run.started_routine_ids, vec![manual_routine]);
    assert!(run.failed_routine_ids.is_empty());
    assert_eq!(svc.routine_runner.started().len(), 3);

    // Another editor of the database runs the rule, but not its creator's routine.
    let run = svc
        .run_smart_rule("macro|bob@rox.one", manual.id)
        .await
        .unwrap();
    assert_eq!(run.matched_count, 2);
    assert!(run.started_routine_ids.is_empty());
    assert_eq!(run.failed_routine_ids, vec![manual_routine]);
    assert_eq!(svc.routine_runner.started().len(), 3);

    let no_match = svc
        .create_smart_rule(
            user,
            routine_rule(db.id, KbSmartRuleTrigger::Manual, "zebra", Uuid::now_v7()),
        )
        .await
        .unwrap();
    let run = svc.run_smart_rule(user, no_match.id).await.unwrap();
    assert_eq!(run.matched_count, 0);
    assert!(run.started_routine_ids.is_empty());
    assert_eq!(svc.routine_runner.started().len(), 3);
}

#[tokio::test]
async fn a_routine_that_fails_to_start_is_reported_without_undoing_record_actions() {
    let svc = KbServiceImpl::with_adapters(
        FakeRepo::default(),
        InMemoryKbBlobStore::new(),
        NoopKbEmbedder,
        RejectingRoutineRunner,
    );
    let user = "macro|alice@rox.one";
    let db = svc
        .create_database(
            user,
            CreateKbDatabaseCommand {
                name: "Notes".into(),
                description: String::new(),
                team_id: None,
            },
        )
        .await
        .unwrap();
    let note = svc
        .create_record(
            user,
            CreateKbRecordCommand {
                database_id: Some(db.id),
                title: Some("Vector index.md".into()),
                content: Some("vector recall notes".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let routine_id = Uuid::now_v7();
    let mut cmd = tag_rule(db.id, KbSmartRuleTrigger::Manual, None);
    cmd.actions
        .push(KbSmartRuleAction::RunRoutine { routine_id });
    let rule = svc.create_smart_rule(user, cmd).await.unwrap();

    let run = svc.run_smart_rule(user, rule.id).await.unwrap();
    assert_eq!(run.modified_record_ids, vec![note.id.clone()]);
    assert!(run.started_routine_ids.is_empty());
    assert_eq!(run.failed_routine_ids, vec![routine_id]);
    let after = svc.get_record(user, &note.id).await.unwrap();
    assert!(after.tags.iter().any(|t| t.name == "vector-db"));
}

#[tokio::test]
async fn each_folder_is_announced_once_when_it_is_created() {
    const USER: &str = "macro|folders@example.com";
    let folders = Arc::new(RecordedFolders::default());
    let svc = KbServiceImpl::in_memory(FakeRepo::default()).with_folder_events(folders.clone());

    // The first capture creates the Inbox; opening the app later must not repeat it.
    svc.create_record(
        USER,
        CreateKbRecordCommand {
            title: Some("note.txt".into()),
            content: Some("text".into()),
            ..serde_json::from_str("{}").unwrap()
        },
    )
    .await
    .unwrap();
    svc.bootstrap(USER).await.unwrap();
    let database = svc
        .create_database(
            USER,
            CreateKbDatabaseCommand {
                name: "Research".into(),
                ..serde_json::from_str(r#"{"name":""}"#).unwrap()
            },
        )
        .await
        .unwrap();
    let group = svc
        .create_group(
            USER,
            serde_json::from_value(serde_json::json!({
                "databaseId": database.id,
                "parentGroupId": "parent-1",
                "name": "Papers",
            }))
            .unwrap(),
        )
        .await
        .unwrap();

    let announced = folders.0.lock().unwrap().clone();
    let summary: Vec<_> = announced
        .iter()
        .map(|folder| {
            assert_eq!(folder.owner_user_id, USER);
            (
                folder.project_id.as_str(),
                folder.name.as_str(),
                folder.parent_project_id.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        [
            ("proj-root", "Inbox", None),
            (database.root_project_id.as_str(), "Research", None),
            (group.project_id.as_str(), "Papers", Some("parent-1")),
        ]
    );
}

#[tokio::test]
async fn a_failing_rule_does_not_fail_the_saved_record() {
    let repo = FakeRepo::default();
    *repo.triggers_fail.lock().unwrap() = true;
    let svc = KbServiceImpl::in_memory(repo.clone());
    let user = "macro|alice@rox.one";

    let note = svc
        .create_record(
            user,
            CreateKbRecordCommand {
                title: Some("Note.md".into()),
                content: Some("note".into()),
                ..Default::default()
            },
        )
        .await
        .expect("the record is saved");
    let tags = svc
        .update_record_tags(
            user,
            &note.id,
            UpdateKbRecordTagsCommand {
                add: vec!["kept".into()],
                ..Default::default()
            },
        )
        .await
        .expect("the tags are saved");

    assert!(tags.iter().any(|tag| tag.name == "kept"));
    assert_eq!(repo.records.lock().unwrap().len(), 1);
}

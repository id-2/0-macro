use super::*;

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(
        path = "../../../../fixtures",
        scripts("email_dynamic_query", "email_outlook_threads", "email_all_mail")
    )
)]
async fn all_mail_excludes_spam_and_trash_before_pagination(
    pool: Pool<Postgres>,
) -> anyhow::Result<()> {
    let repo = EmailPgRepo::new(
        pool.clone(),
        std::sync::Arc::new(entity_access_outbound::PgAccessRepository::new(pool)),
    );
    let viewer = RoxUserIdStr::parse_from_str("macro|mail@example.com")?;
    for (link, mixed, archived) in [
        (
            uuid::uuid!("aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa"),
            uuid::uuid!("0b000000-0000-0000-0000-000000000102"),
            uuid::uuid!("0b000000-0000-0000-0000-000000000101"),
        ),
        (
            uuid::uuid!("0a000000-0000-0000-0000-000000000001"),
            uuid::uuid!("0b000000-0000-0000-0000-000000000202"),
            uuid::uuid!("0b000000-0000-0000-0000-000000000201"),
        ),
    ] {
        for filter in [
            None,
            Some(Arc::new(Expr::val(EmailLiteral::CalendarOnly(false)))),
        ] {
            let page = repo
                .previews_for_view_cursor(
                    PreviewCursorQuery {
                        view: PreviewView::StandardLabel(PreviewViewStandardLabel::All),
                        link_ids: vec![link],
                        limit: 2,
                        team_id: None,
                        query: Query::new(None, SimpleSortMethod::UpdatedAt, filter.clone()),
                    },
                    viewer.clone(),
                )
                .await?;
            assert_eq!(
                page.iter().map(|row| row.id).collect::<Vec<_>>(),
                [mixed, archived]
            );
            assert_eq!(page[0].name.as_deref(), Some("Mixed normal mail"));
            assert_eq!(page[0].updated_at, page[0].sort_ts);
            let next = repo
                .previews_for_view_cursor(
                    PreviewCursorQuery {
                        view: PreviewView::StandardLabel(PreviewViewStandardLabel::All),
                        link_ids: vec![link],
                        limit: 2,
                        team_id: None,
                        query: Query::new(
                            Some(Cursor {
                                id: mixed,
                                limit: 2,
                                val: CursorVal {
                                    sort_type: SimpleSortMethod::UpdatedAt,
                                    last_val: page[0].sort_ts,
                                },
                                filter: filter.clone(),
                            }),
                            SimpleSortMethod::UpdatedAt,
                            filter,
                        ),
                    },
                    viewer.clone(),
                )
                .await?;
            assert_eq!(next[0].id, archived);
            assert!(!next.iter().any(|row| row.id == mixed));
        }
    }
    Ok(())
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(
        path = "../../../../fixtures",
        scripts("email_dynamic_query", "email_outlook_threads", "email_all_mail")
    )
)]
async fn all_mail_cache_and_draft_baselines_exclude_spam_and_trash(
    pool: Pool<Postgres>,
) -> anyhow::Result<()> {
    let repo = EmailPgRepo::new(
        pool.clone(),
        std::sync::Arc::new(entity_access_outbound::PgAccessRepository::new(pool)),
    );
    let viewer = RoxUserIdStr::parse_from_str("macro|mail@example.com")?;
    let mixed = [
        uuid::uuid!("0b000000-0000-0000-0000-000000000102"),
        uuid::uuid!("0b000000-0000-0000-0000-000000000202"),
    ];
    let excluded = [
        uuid::uuid!("0b000000-0000-0000-0000-000000000103"),
        uuid::uuid!("0b000000-0000-0000-0000-000000000104"),
        uuid::uuid!("0b000000-0000-0000-0000-000000000203"),
        uuid::uuid!("0b000000-0000-0000-0000-000000000204"),
    ];
    let rows = repo
        .thread_mail_projections_by_ids(viewer, &[mixed.as_slice(), excluded.as_slice()].concat())
        .await?;
    assert_eq!(rows.len(), 6);
    for row in rows {
        let baseline = &row.draft_state.as_ref().unwrap().baseline;
        if mixed.contains(&row.thread_id) {
            assert_eq!(
                row.previews.all.as_ref().unwrap().subject.as_deref(),
                Some("Mixed normal mail")
            );
            assert_eq!(baseline.preview, row.previews.all);
        } else {
            assert!(row.previews.all.is_none());
            assert!(baseline.preview.is_none());
            assert!(baseline.preview_ts.is_none());
        }
    }
    Ok(())
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(
        path = "../../../../fixtures",
        scripts("email_dynamic_query", "email_outlook_threads", "email_all_mail")
    )
)]
async fn all_mail_keeps_provider_drafts_without_received_or_sent_dates(
    pool: Pool<Postgres>,
) -> anyhow::Result<()> {
    let message = uuid::uuid!("0a000000-0000-0000-0000-0000000000b1");
    let thread = uuid::uuid!("0a000000-0000-0000-0000-0000000000a1");
    let link = uuid::uuid!("0a000000-0000-0000-0000-000000000001");
    sqlx::query!(
        "UPDATE email_messages SET is_draft = true, internal_date_ts = NULL WHERE id = $1",
        message
    )
    .execute(&pool)
    .await?;
    let mut conn = pool.acquire().await?;
    email_db_client::threads::update::recompute_thread_metadata(&mut conn, thread, link).await?;
    let timestamp = sqlx::query_scalar!(
        "SELECT latest_non_spam_message_ts FROM email_threads WHERE id = $1",
        thread
    )
    .fetch_one(&pool)
    .await?;
    let created_at = sqlx::query_scalar!(
        "SELECT created_at FROM email_messages WHERE id = $1",
        message
    )
    .fetch_one(&pool)
    .await?;
    assert_eq!(timestamp, Some(created_at));
    let repo = EmailPgRepo::new(
        pool.clone(),
        std::sync::Arc::new(entity_access_outbound::PgAccessRepository::new(
            pool.clone(),
        )),
    );
    let viewer = RoxUserIdStr::parse_from_str("macro|mail@example.com")?;
    let projections = repo
        .thread_mail_projections_by_ids(viewer.clone(), &[thread])
        .await?;
    let projection = &projections[0];
    assert_eq!(projection.previews.all.as_ref().unwrap().id, message);
    let draft = &projection.draft_state.as_ref().unwrap().drafts[0];
    assert_eq!(draft.facts.preview.as_ref().unwrap().id, message);
    assert!(
        draft.facts.latest_non_spam_message_ts.is_some(),
        "clean drafts retain All Mail eligibility without provider timestamps"
    );
    for filter in [
        None,
        Some(Arc::new(Expr::val(EmailLiteral::CalendarOnly(false)))),
    ] {
        let page = repo
            .previews_for_view_cursor(
                PreviewCursorQuery {
                    view: PreviewView::StandardLabel(PreviewViewStandardLabel::All),
                    link_ids: vec![link],
                    limit: 50,
                    team_id: None,
                    query: Query::new(None, SimpleSortMethod::UpdatedAt, filter),
                },
                viewer.clone(),
            )
            .await?;
        assert!(page.iter().any(|row| row.id == thread));
    }
    sqlx::query!(
        r#"UPDATE email_messages SET mailbox_state = '{"in_junk":true}'::jsonb WHERE id = $1"#,
        message
    )
    .execute(&pool)
    .await?;
    let projections = repo
        .thread_mail_projections_by_ids(viewer, &[thread])
        .await?;
    assert!(projections[0].previews.all.is_none());
    let junk = &projections[0].draft_state.as_ref().unwrap().drafts[0];
    assert!(junk.facts.latest_non_spam_message_ts.is_none());
    assert_eq!(
        junk.facts.preview.as_ref().unwrap().id,
        message,
        "junk drafts retain their own tab preview"
    );
    Ok(())
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(
        path = "../../../../fixtures",
        scripts("email_dynamic_query", "email_outlook_threads", "email_all_mail")
    )
)]
async fn all_mail_excludes_synced_macro_drafts_in_junk_and_trash(
    pool: Pool<Postgres>,
) -> anyhow::Result<()> {
    let message = uuid::uuid!("0a000000-0000-0000-0000-0000000000b1");
    let thread = uuid::uuid!("0a000000-0000-0000-0000-0000000000a1");
    let link = uuid::uuid!("0a000000-0000-0000-0000-000000000001");
    sqlx::query!(
        "UPDATE email_messages SET is_draft = true, internal_date_ts = NULL WHERE id = $1",
        message
    )
    .execute(&pool)
    .await?;
    sqlx::query!(
        r#"INSERT INTO email_mailbox_drafts
            (message_id, link_id, generation, actor_id, desired_content, state)
            VALUES ($1, $2, 1, 'macro|mail@example.com', '{}'::jsonb, 'synced')"#,
        message,
        link
    )
    .execute(&pool)
    .await?;
    let repo = EmailPgRepo::new(
        pool.clone(),
        std::sync::Arc::new(entity_access_outbound::PgAccessRepository::new(
            pool.clone(),
        )),
    );
    let viewer = RoxUserIdStr::parse_from_str("macro|mail@example.com")?;
    for mailbox_state in [
        serde_json::json!({"in_junk": true}),
        serde_json::json!({"in_trash": true}),
    ] {
        sqlx::query!(
            "UPDATE email_messages SET mailbox_state = $2 WHERE id = $1",
            message,
            mailbox_state
        )
        .execute(&pool)
        .await?;
        let mut conn = pool.acquire().await?;
        email_db_client::threads::update::recompute_thread_metadata(&mut conn, thread, link)
            .await?;
        let timestamp = sqlx::query_scalar!(
            "SELECT latest_non_spam_message_ts FROM email_threads WHERE id = $1",
            thread
        )
        .fetch_one(&pool)
        .await?;
        assert!(timestamp.is_none(), "isolated drafts cannot order All Mail");
        let projections = repo
            .thread_mail_projections_by_ids(viewer.clone(), &[thread])
            .await?;
        assert!(projections[0].previews.all.is_none());
        let draft = &projections[0].draft_state.as_ref().unwrap().drafts[0];
        assert!(draft.rox_draft, "synced drafts retain Macro ownership");
        assert!(draft.facts.latest_non_spam_message_ts.is_none());

        let clean = Uuid::now_v7();
        let clean_timestamp = chrono::DateTime::parse_from_rfc3339("2025-01-01T00:00:00Z")?
            .with_timezone(&chrono::Utc);
        sqlx::query!(
            r#"INSERT INTO email_messages (id, thread_id, link_id, provider_id, internal_date_ts)
                VALUES ($1, $2, $3, 'clean-message', $4)"#,
            clean,
            thread,
            link,
            clean_timestamp
        )
        .execute(&pool)
        .await?;
        email_db_client::threads::update::recompute_thread_metadata(&mut conn, thread, link)
            .await?;
        let mixed = repo
            .thread_mail_projections_by_ids(viewer.clone(), &[thread])
            .await?;
        assert_eq!(mixed[0].previews.all.as_ref().unwrap().id, clean);
        assert_eq!(
            mixed[0].cache_facts.latest_non_spam_message_ts,
            Some(clean_timestamp)
        );
        sqlx::query!("DELETE FROM email_messages WHERE id = $1", clean)
            .execute(&pool)
            .await?;
    }
    Ok(())
}

#[cfg(feature = "mailbox")]
mod historical_import {
    use super::*;
    use email_core::mail_import::{ImportBlob, ImportError, ImportRepository, models::*};
    use email_types::service::{address::ContactInfo, attachment::Attachment, message::Message};
    use sha2::{Digest, Sha256};

    const RAW: &[u8] = b"Subject: Historical\r\nContent-Type: multipart/mixed; boundary=x\r\n\r\n--x\r\nContent-Type: text/plain\r\n\r\nHistorical body\r\n--x\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment; filename=bytes.bin\r\nContent-Transfer-Encoding: base64\r\n\r\nAAH/\r\n--x--\r\n";

    fn manifest(target: Uuid) -> CreateImport {
        let entry = ImportEntry {
            key: "first".into(),
            filename: "historical.eml".into(),
            sha256: format!("{:x}", Sha256::digest(RAW)),
            size: RAW.len() as u64,
            received_at: Some(Utc.with_ymd_and_hms(2020, 1, 2, 10, 0, 0).unwrap()),
            is_read: false,
            is_starred: true,
            folders: vec!["Archive/2020".into()],
        };
        let mut second = entry.clone();
        second.key = "second".into();
        CreateImport {
            id: Uuid::now_v7(),
            target_link_id: target,
            entries: vec![entry, second],
            fallback_received_at: chrono::DateTime::from_timestamp_micros(
                Utc::now().timestamp_micros(),
            )
            .unwrap(),
            source: None,
        }
    }
    fn message(manifest: &CreateImport, entry: &ImportEntry) -> Message {
        let now = Utc::now();
        Message {
            db_id: Uuid::now_v7(),
            provider_id: Some(format!("import:{}:{}", manifest.id, entry.key)),
            thread_db_id: Uuid::now_v7(),
            provider_thread_id: Some(format!("import:{}:{}", manifest.id, entry.key)),
            replying_to_id: None,
            global_id: Some("<same-message-id@example.invalid>".into()),
            link_id: manifest.target_link_id,
            subject: Some("Historical".into()),
            snippet: Some("Historical body".into()),
            provider_history_id: None,
            internal_date_ts: entry.received_at,
            sent_at: entry.received_at,
            size_estimate: Some(RAW.len() as i64),
            is_read: false,
            is_starred: true,
            is_sent: false,
            is_draft: false,
            scheduled_send_time: None,
            has_attachments: true,
            from: None,
            to: Vec::new(),
            cc: Vec::new(),
            bcc: Vec::new(),
            labels: Vec::new(),
            body_text: Some("Historical body".into()),
            body_html_sanitized: None,
            body_rox: None,
            attachments: vec![Attachment {
                db_id: Uuid::now_v7(),
                provider_id: Some("2".into()),
                data_url: None,
                reference_url: None,
                filename: Some("bytes.bin".into()),
                mime_type: Some("application/octet-stream".into()),
                size_bytes: Some(3),
                content_id: None,
                sfs_id: None,
            }],
            attachments_draft: Vec::new(),
            attachments_forwarded: Vec::new(),
            headers_json: None,
            created_at: now,
            updated_at: now,
        }
    }
    fn blobs(manifest: &CreateImport, entry: &ImportEntry) -> Vec<ImportBlob> {
        let prefix = format!(
            "mail-import/{}/{}/{}/",
            manifest.id,
            entry.key,
            Uuid::now_v7()
        );
        vec![
            ImportBlob {
                key: format!("{prefix}source/{}", entry.sha256),
                sha256: entry.sha256.clone(),
                size: entry.size as i64,
                attachment_provider_id: None,
            },
            ImportBlob {
                key: format!("{prefix}attachment/bytes"),
                sha256: format!("{:x}", Sha256::digest([0, 1, 255])),
                size: 3,
                attachment_provider_id: Some("2".into()),
            },
        ]
    }

    fn message_with_contacts(manifest: &CreateImport, entry: &ImportEntry) -> Message {
        let mut message = message(manifest, entry);
        message.from = Some(ContactInfo {
            email: "sender@example.invalid".into(),
            name: Some("Archive sender".into()),
            photo_url: None,
        });
        message.to.push(ContactInfo {
            email: "recipient@example.invalid".into(),
            name: Some("Archive recipient".into()),
            photo_url: None,
        });
        message
    }

    #[sqlx::test(
        migrator = "ROX_DB_MIGRATIONS",
        fixtures(path = "../../../../fixtures", scripts("email_message"))
    )]
    async fn historical_import_reconstructs_source_folders_as_labels(
        pool: Pool<Postgres>,
    ) -> anyhow::Result<()> {
        let owner = inbox_owner(&pool).await;
        let target = Uuid::now_v7();
        sqlx::query!(r#"INSERT INTO email_links (id,rox_id,fusionauth_user_id,email_address,provider,is_sync_active,is_primary)
            VALUES ($1,$2,'fa-user-1','archive@example.invalid','ROX',false,false)"#, target, owner.as_ref()).execute(&pool).await?;
        let existing = Uuid::now_v7();
        sqlx::query!(
            "INSERT INTO email_labels (id,link_id,provider_label_id,name,type) VALUES ($1,$2,'Work','Work','User')",
            existing,
            target
        )
        .execute(&pool)
        .await?;
        let repo = EmailPgRepo::new(
            pool.clone(),
            Arc::new(entity_access_outbound::PgAccessRepository::new(
                pool.clone(),
            )),
        );
        let mut input = manifest(target);
        // One source message with several labels, and one source draft.
        input.entries[0].folders = vec![
            "Inbox".into(),
            "Work".into(),
            "Clients/Alpha".into(),
            "Archive".into(),
        ];
        input.entries[1].folders = vec!["Drafts".into()];
        ImportRepository::create(&repo, &owner, &input).await?;
        repo.control(&owner, input.id, ImportAction::Start).await?;
        let mut messages = Vec::new();
        for entry in &input.entries {
            let references = blobs(&input, entry);
            repo.stage(&owner, input.id, &entry.key, &references, ImportReceiptKind::Item)
                .await?;
            let ImportUploadReceipt::Item(receipt) = repo
                .commit(
                    &owner,
                    input.id,
                    &entry.key,
                    message(&input, entry),
                    &references,
                    ImportReceiptKind::Item,
                )
                .await?
            else {
                anyhow::bail!("expected an item receipt");
            };
            messages.push(receipt.item.message_id.unwrap());
        }
        // A repeated upload after a lost reply reuses the committed message.
        let entry = &input.entries[0];
        let references = blobs(&input, entry);
        let ImportUploadReceipt::Item(repeat) = repo
            .commit(
                &owner,
                input.id,
                &entry.key,
                message(&input, entry),
                &references,
                ImportReceiptKind::Item,
            )
            .await?
        else {
            anyhow::bail!("expected an item receipt");
        };
        assert_eq!(repeat.item.message_id, Some(messages[0]));
        let message_count = sqlx::query_scalar!(
            "SELECT count(*) FROM email_messages WHERE link_id = $1",
            target
        )
        .fetch_one(&pool)
        .await?;
        assert_eq!(message_count, Some(2));

        let labelled = sqlx::query!(
            r#"SELECT l.id, l.provider_label_id, l.type::text AS "kind!"
            FROM email_message_labels ml JOIN email_labels l ON l.id = ml.label_id
            WHERE ml.message_id = $1 ORDER BY l.provider_label_id"#,
            messages[0]
        )
        .fetch_all(&pool)
        .await?;
        assert_eq!(
            labelled
                .iter()
                .map(|row| (row.provider_label_id.as_str(), row.kind.as_str()))
                .collect::<Vec<_>>(),
            [
                ("Clients/Alpha", "User"),
                ("INBOX", "System"),
                ("Work", "User")
            ]
        );
        assert_eq!(labelled[2].id, existing, "an existing label is reused");
        let work_labels = sqlx::query_scalar!(
            "SELECT count(*) FROM email_labels WHERE link_id = $1 AND provider_label_id = 'Work'",
            target
        )
        .fetch_one(&pool)
        .await?;
        assert_eq!(work_labels, Some(1));

        let views = sqlx::query!(
            r#"SELECT m.id, m.is_draft, m.is_sent, t.inbox_visible,
                ARRAY(SELECT l.provider_label_id FROM email_message_labels ml
                    JOIN email_labels l ON l.id = ml.label_id WHERE ml.message_id = m.id) AS "labels!"
            FROM email_messages m JOIN email_threads t ON t.id = m.thread_id
            WHERE m.id = ANY($1) ORDER BY m.id = $2 DESC"#,
            &messages,
            messages[0]
        )
        .fetch_all(&pool)
        .await?;
        assert!(views[0].inbox_visible, "an Inbox source message is in the inbox");
        assert_eq!(views[1].labels, ["DRAFT"]);
        // A source draft is filed under Drafts but never becomes sendable.
        assert!(!views[1].is_draft && !views[1].is_sent && !views[1].inbox_visible);
        Ok(())
    }

    struct ImportCheckpoint {
        name: &'static str,
        reached: tokio::sync::watch::Sender<usize>,
    }

    impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for ImportCheckpoint {
        fn on_new_span(
            &self,
            attrs: &tracing::span::Attributes<'_>,
            _id: &tracing::span::Id,
            _ctx: tracing_subscriber::layer::Context<'_, S>,
        ) {
            if attrs.metadata().name() == self.name {
                self.reached.send_modify(|count| *count += 1);
            }
        }
    }

    #[sqlx::test(
        migrator = "ROX_DB_MIGRATIONS",
        fixtures(path = "../../../../fixtures", scripts("email_message"))
    )]
    async fn historical_import_keyed_snapshot_keeps_canonical_fallback_dates(
        pool: Pool<Postgres>,
    ) -> anyhow::Result<()> {
        let owner = inbox_owner(&pool).await;
        let target = Uuid::now_v7();
        sqlx::query!(r#"INSERT INTO email_links (id,rox_id,fusionauth_user_id,email_address,provider,is_sync_active,is_primary)
            VALUES ($1,$2,'fa-user-1','archive@example.invalid','ROX',false,false)"#, target, owner.as_ref()).execute(&pool).await?;
        let repo = EmailPgRepo::new(
            pool.clone(),
            Arc::new(entity_access_outbound::PgAccessRepository::new(
                pool.clone(),
            )),
        );
        for date in ["0000-01-01T00:00:00Z", "2020-09-26T12:34:56.123456Z"] {
            let mut wire = serde_json::to_value(manifest(target))?;
            wire["fallback_received_at"] = date.into();
            let input: CreateImport = serde_json::from_value(wire)?;
            let full = ImportRepository::create(&repo, &owner, &input).await?;
            let compact = repo
                .get_item(&owner, full.id, &input.entries[0].key)
                .await?;
            assert_eq!(compact.fallback_received_at, full.fallback_received_at);
            assert_eq!(serde_json::to_value(compact.fallback_received_at)?, date);
        }
        Ok(())
    }

    #[sqlx::test(
        migrator = "ROX_DB_MIGRATIONS",
        fixtures(path = "../../../../fixtures", scripts("email_message"))
    )]
    async fn historical_import_is_owner_only_atomic_repeat_safe_and_does_not_resurrect_deleted_mail(
        pool: Pool<Postgres>,
    ) -> anyhow::Result<()> {
        let owner = inbox_owner(&pool).await;
        let target = Uuid::now_v7();
        sqlx::query!(r#"INSERT INTO email_links (id,rox_id,fusionauth_user_id,email_address,provider,is_sync_active,is_primary)
            VALUES ($1,$2,'fa-user-1','archive@example.invalid','ROX',false,false)"#, target, owner.as_ref()).execute(&pool).await?;
        let repo = EmailPgRepo::new(
            pool.clone(),
            Arc::new(entity_access_outbound::PgAccessRepository::new(
                pool.clone(),
            )),
        );
        let input = manifest(target);
        assert_eq!(
            ImportRepository::create(&repo, &owner, &input).await?.state,
            ImportState::Planned
        );
        assert_eq!(
            ImportRepository::create(&repo, &owner, &input)
                .await?
                .counts
                .total,
            2
        );
        for state in ["pending", "failed"] {
            let projection = Uuid::now_v7();
            for (message_id, thread_id) in [(Some(projection), None), (None, Some(projection))] {
                let error = sqlx::query!(
                    "UPDATE email_import_items SET state = $3,message_id = $4,thread_id = $5 WHERE job_id = $1 AND key = $2",
                    input.id, "first", state, message_id, thread_id,
                )
                .execute(&pool)
                .await
                .expect_err("a pending or failed receipt must not store half an ID pair");
                assert_eq!(
                    error
                        .as_database_error()
                        .and_then(|error| error.constraint()),
                    Some("email_import_items_projection_ids_paired")
                );
            }
        }
        let mut changed = input.clone();
        changed.entries[0].filename = "changed.eml".into();
        assert!(matches!(
            ImportRepository::create(&repo, &owner, &changed).await,
            Err(ImportError::Conflict(_))
        ));
        let stranger = RoxUserIdStr::try_from_email("stranger@example.invalid")?;
        assert!(matches!(
            ImportRepository::get(&repo, &stranger, input.id).await,
            Err(ImportError::NotFound)
        ));
        let mut foreign = input.clone();
        foreign.id = Uuid::now_v7();
        assert!(matches!(
            ImportRepository::create(&repo, &stranger, &foreign).await,
            Err(ImportError::Forbidden)
        ));
        let entry = &input.entries[0];
        let references = blobs(&input, entry);
        assert!(matches!(
            repo.stage(
                &owner,
                input.id,
                &entry.key,
                &references,
                ImportReceiptKind::Job
            )
            .await,
            Err(ImportError::Conflict(_))
        ));
        repo.control(&owner, input.id, ImportAction::Start).await?;
        repo.stage(
            &owner,
            input.id,
            &entry.key,
            &references,
            ImportReceiptKind::Job,
        )
        .await?;
        let ImportUploadReceipt::Job(committed) = repo
            .commit(
                &owner,
                input.id,
                &entry.key,
                message(&input, entry),
                &references,
                ImportReceiptKind::Job,
            )
            .await?
        else {
            anyhow::bail!("expected the full import job");
        };
        let receipt = &committed.entries[0];
        let keyed = repo.get_item(&owner, input.id, &entry.key).await?;
        assert_eq!(keyed.fallback_received_at, input.fallback_received_at);
        assert_eq!(keyed.receipt.item.entry, *entry);
        assert_eq!(keyed.receipt.item.message_id, receipt.message_id);
        for (actor, key) in [(&stranger, entry.key.as_str()), (&owner, "absent")] {
            assert!(matches!(
                repo.get_item(actor, input.id, key).await,
                Err(ImportError::NotFound)
            ));
        }
        let message_id = receipt.message_id.unwrap();
        let thread_id = receipt.thread_id.unwrap();
        assert_eq!(committed.counts.imported, 1);
        let source = email_core::message_source::MessageSourceRepository::message_source_record(
            &repo, message_id,
        )
        .await?
        .unwrap();
        assert_eq!(source.blob.unwrap().key, references[0].key);
        let provider_source =
            email_core::message_source::MessageSourceRepository::message_source_record(
                &repo,
                uuid::uuid!("ee000001-0000-0000-0000-000000000001"),
            )
            .await?
            .unwrap();
        assert!(provider_source.blob.is_none());
        assert_eq!(provider_source.message_provider_id, "provider-msg-1");
        let object_keys: Vec<_> = references.iter().map(|blob| blob.key.clone()).collect();
        assert_eq!(sqlx::query_scalar!(r#"SELECT count(*) AS "count!" FROM email_draft_object_cleanup WHERE object_key = ANY($1)"#, &object_keys).fetch_one(&pool).await?, 0);

        // A stale cleanup request must not lease the exact original while its
        // live message still references it, even when the queue row is due.
        sqlx::query!("INSERT INTO email_draft_object_cleanup (object_key,available_at) VALUES ($1,now() + interval '1 day') ON CONFLICT DO NOTHING", references[0].key)
            .execute(&pool)
            .await?;
        sqlx::query!(
            "UPDATE email_draft_object_cleanup SET available_at = now() WHERE object_key = $1",
            references[0].key
        )
        .execute(&pool)
        .await?;
        assert!(
            email_core::attachment_cleanup::DraftObjectCleanupRepository::claim_object_cleanup(
                &repo,
                Uuid::now_v7(),
            )
            .await?
            .is_none()
        );

        let facts = sqlx::query!(r#"SELECT m.is_read,m.is_starred,m.is_draft,m.is_sent,t.inbox_visible,t.latest_non_spam_message_ts,
            b.sha256,b.size_bytes FROM email_messages m JOIN email_threads t ON t.id = m.thread_id
            JOIN email_message_source_blobs b ON b.message_id = m.id WHERE m.id = $1"#, message_id).fetch_one(&pool).await?;
        assert!(
            !facts.is_read
                && facts.is_starred
                && !facts.is_draft
                && !facts.is_sent
                && !facts.inbox_visible
        );
        assert_eq!(facts.latest_non_spam_message_ts, entry.received_at);
        assert_eq!(facts.sha256, entry.sha256);
        assert_eq!(facts.size_bytes, entry.size as i64);
        assert_eq!(
            sqlx::query_scalar!(
                r#"SELECT count(*) AS "count!" FROM email_attachment_blobs b
            JOIN email_attachments a ON a.id = b.attachment_id WHERE a.message_id = $1"#,
                message_id
            )
            .fetch_one(&pool)
            .await?,
            1
        );
        let page = repo
            .previews_for_view_cursor(
                PreviewCursorQuery {
                    view: PreviewView::StandardLabel(PreviewViewStandardLabel::All),
                    link_ids: vec![target],
                    limit: 10,
                    team_id: None,
                    query: Query::new(None, SimpleSortMethod::UpdatedAt, None),
                },
                owner.clone(),
            )
            .await?;
        assert_eq!(
            page.iter().map(|row| row.id).collect::<Vec<_>>(),
            vec![thread_id]
        );
        sqlx::query!(
            "UPDATE email_messages SET is_read = true,is_starred = false WHERE id = $1",
            message_id
        )
        .execute(&pool)
        .await?;
        let ImportUploadReceipt::Job(retry) = repo
            .commit(
                &owner,
                input.id,
                &entry.key,
                message(&input, entry),
                &references,
                ImportReceiptKind::Job,
            )
            .await?
        else {
            anyhow::bail!("expected the full import job");
        };
        assert_eq!(retry.entries[0].message_id, Some(message_id));
        let flags = sqlx::query!(
            "SELECT is_read,is_starred FROM email_messages WHERE id = $1",
            message_id
        )
        .fetch_one(&pool)
        .await?;
        assert!(flags.is_read && !flags.is_starred);
        sqlx::query!("DELETE FROM email_messages WHERE id = $1", message_id)
            .execute(&pool)
            .await?;
        assert_eq!(sqlx::query_scalar!(r#"SELECT count(*) AS "count!" FROM email_draft_object_cleanup WHERE object_key = ANY($1)"#, &object_keys).fetch_one(&pool).await?, 2);
        let ImportUploadReceipt::Job(deleted) = repo
            .commit(
                &owner,
                input.id,
                &entry.key,
                message(&input, entry),
                &references,
                ImportReceiptKind::Job,
            )
            .await?
        else {
            anyhow::bail!("expected the full import job");
        };
        assert!(deleted.entries[0].deleted);
        assert_eq!(deleted.entries[0].message_id, Some(message_id));
        let ImportUploadReceipt::Item(replayed) = repo
            .stage(
                &owner,
                input.id,
                &entry.key,
                &references,
                ImportReceiptKind::Item,
            )
            .await?
            .ok_or_else(|| anyhow::anyhow!("terminal stage did not return its receipt"))?
        else {
            anyhow::bail!("expected the keyed import item");
        };
        assert!(replayed.item.deleted);
        assert_eq!(replayed.item.message_id, Some(message_id));
        assert_eq!(replayed.item.thread_id, Some(thread_id));
        assert_eq!(deleted.counts.imported, 1);
        let second = &input.entries[1];
        let second_blobs = blobs(&input, second);
        repo.stage(
            &owner,
            input.id,
            &second.key,
            &second_blobs,
            ImportReceiptKind::Job,
        )
        .await?;
        repo.control(&owner, input.id, ImportAction::Pause).await?;
        assert!(matches!(
            repo.commit(
                &owner,
                input.id,
                &second.key,
                message(&input, second),
                &second_blobs,
                ImportReceiptKind::Job,
            )
            .await,
            Err(ImportError::Paused)
        ));
        repo.control(&owner, input.id, ImportAction::Resume).await?;
        let ImportUploadReceipt::Job(done) = repo
            .commit(
                &owner,
                input.id,
                &second.key,
                message(&input, second),
                &second_blobs,
                ImportReceiptKind::Job,
            )
            .await?
        else {
            anyhow::bail!("expected the full import job");
        };
        assert_eq!(done.state, ImportState::Completed);
        assert_eq!(done.counts.imported, 2);
        assert_ne!(done.entries[1].message_id, Some(message_id));
        assert!(matches!(
            repo.control(&owner, input.id, ImportAction::Start).await,
            Err(ImportError::Conflict(_))
        ));
        Ok(())
    }

    #[sqlx::test(
        migrator = "ROX_DB_MIGRATIONS",
        fixtures(path = "../../../../fixtures", scripts("email_message"))
    )]
    async fn historical_import_cancel_removal_and_expired_cleanup_reservations_fence_commit(
        pool: Pool<Postgres>,
    ) -> anyhow::Result<()> {
        let owner = inbox_owner(&pool).await;
        let target = Uuid::now_v7();
        sqlx::query!(r#"INSERT INTO email_links (id,rox_id,fusionauth_user_id,email_address,provider,is_sync_active,is_primary)
            VALUES ($1,$2,'fa-user-1','archive@example.invalid','ROX',false,false)"#, target, owner.as_ref()).execute(&pool).await?;
        let repo = EmailPgRepo::new(
            pool.clone(),
            Arc::new(entity_access_outbound::PgAccessRepository::new(
                pool.clone(),
            )),
        );
        let input = manifest(target);
        let entry = &input.entries[0];
        let references = blobs(&input, entry);
        sqlx::query!(
            "INSERT INTO email_contacts (id,link_id,email_address) VALUES ($1,$2,'recipient@example.invalid')",
            Uuid::now_v7(),
            target
        )
        .execute(&pool)
        .await?;
        ImportRepository::create(&repo, &owner, &input).await?;
        repo.control(&owner, input.id, ImportAction::Start).await?;
        repo.stage(
            &owner,
            input.id,
            &entry.key,
            &references,
            ImportReceiptKind::Job,
        )
        .await?;
        sqlx::query!(
            "DELETE FROM email_draft_object_cleanup WHERE object_key = $1",
            &references[0].key
        )
        .execute(&pool)
        .await?;
        assert!(matches!(
            repo.commit(
                &owner,
                input.id,
                &entry.key,
                message_with_contacts(&input, entry),
                &references,
                ImportReceiptKind::Job,
            )
            .await,
            Err(ImportError::Busy)
        ));
        let fresh = blobs(&input, entry);
        repo.stage(&owner, input.id, &entry.key, &fresh, ImportReceiptKind::Job)
            .await?;
        sqlx::query!("UPDATE email_draft_object_cleanup SET lease_id = $2,lease_until = now() - interval '1 minute' WHERE object_key = $1",
            &fresh[0].key, Uuid::now_v7()).execute(&pool).await?;
        assert!(matches!(
            repo.commit(
                &owner,
                input.id,
                &entry.key,
                message_with_contacts(&input, entry),
                &fresh,
                ImportReceiptKind::Job,
            )
            .await,
            Err(ImportError::Busy)
        ));
        let expired = blobs(&input, entry);
        repo.stage(
            &owner,
            input.id,
            &entry.key,
            &expired,
            ImportReceiptKind::Job,
        )
        .await?;
        #[allow(clippy::disallowed_methods)]
        sqlx::query(
            "UPDATE email_draft_object_cleanup SET available_at = now() - interval '1 minute', lease_id = NULL, lease_until = NULL WHERE object_key = $1",
        )
        .bind(&expired[0].key)
        .execute(&pool)
        .await?;
        assert!(matches!(
            repo.commit(
                &owner,
                input.id,
                &entry.key,
                message_with_contacts(&input, entry),
                &expired,
                ImportReceiptKind::Job,
            )
            .await,
            Err(ImportError::Busy)
        ));
        // Fail after contacts were written, proving their changes roll back
        // with the message rather than committing in an earlier pool call.
        let rollback_blobs = blobs(&input, entry);
        repo.stage(
            &owner,
            input.id,
            &entry.key,
            &rollback_blobs,
            ImportReceiptKind::Job,
        )
        .await?;
        let mut duplicate_id = message_with_contacts(&input, entry);
        duplicate_id.db_id = uuid::uuid!("ee000001-0000-0000-0000-000000000001");
        assert!(matches!(
            repo.commit(
                &owner,
                input.id,
                &entry.key,
                duplicate_id,
                &rollback_blobs,
                ImportReceiptKind::Job
            )
            .await,
            Err(ImportError::Infrastructure)
        ));
        let contacts = sqlx::query!(
            "SELECT email_address,name FROM email_contacts WHERE link_id = $1 ORDER BY email_address",
            target
        )
        .fetch_all(&pool)
        .await?;
        assert_eq!(contacts.len(), 1);
        assert_eq!(contacts[0].email_address, "recipient@example.invalid");
        assert!(contacts[0].name.is_none());
        repo.control(&owner, input.id, ImportAction::Cancel).await?;
        assert!(matches!(
            repo.commit(
                &owner,
                input.id,
                &entry.key,
                message(&input, entry),
                &fresh,
                ImportReceiptKind::Job
            )
            .await,
            Err(ImportError::Cancelled)
        ));
        assert_eq!(
            sqlx::query_scalar!(
                r#"SELECT count(*) AS "count!" FROM email_messages WHERE link_id = $1"#,
                target
            )
            .fetch_one(&pool)
            .await?,
            0
        );
        sqlx::query!(
            "UPDATE email_links SET disconnect_requested_at = now() WHERE id = $1",
            target
        )
        .execute(&pool)
        .await?;
        let mut new_input = input.clone();
        new_input.id = Uuid::now_v7();
        assert!(matches!(
            ImportRepository::create(&repo, &owner, &new_input).await,
            Err(ImportError::Forbidden)
        ));
        assert!(matches!(
            ImportRepository::get(&repo, &owner, input.id).await,
            Err(ImportError::NotFound)
        ));
        Ok(())
    }
    #[sqlx::test(
        migrator = "ROX_DB_MIGRATIONS",
        fixtures(path = "../../../../fixtures", scripts("email_message"))
    )]
    async fn historical_import_contact_transaction_allows_concurrent_fk_inserts(
        pool: Pool<Postgres>,
    ) -> anyhow::Result<()> {
        use tracing_subscriber::layer::SubscriberExt;
        let owner = inbox_owner(&pool).await;
        let target = Uuid::now_v7();
        sqlx::query!(r#"INSERT INTO email_links (id,rox_id,fusionauth_user_id,email_address,provider,is_sync_active,is_primary)
            VALUES ($1,$2,'fa-user-1','archive@example.invalid','ROX',false,false)"#, target, owner.as_ref()).execute(&pool).await?;
        let repo = EmailPgRepo::new(
            pool.clone(),
            Arc::new(entity_access_outbound::PgAccessRepository::new(
                pool.clone(),
            )),
        );
        let input = manifest(target);
        let entry = input.entries[0].clone();
        let references = blobs(&input, &entry);
        ImportRepository::create(&repo, &owner, &input).await?;
        repo.control(&owner, input.id, ImportAction::Start).await?;
        repo.stage(
            &owner,
            input.id,
            &entry.key,
            &references,
            ImportReceiptKind::Job,
        )
        .await?;

        let mut concurrent = pool.begin().await?;
        sqlx::query!(
            "INSERT INTO email_contacts (id,link_id,email_address) VALUES ($1,$2,'sender@example.invalid')",
            Uuid::now_v7(), target
        )
        .execute(&mut *concurrent)
        .await?;
        let imported_message = message_with_contacts(&input, &entry);
        let (reached, mut checkpoint) = tokio::sync::watch::channel(0);
        let _guard = tracing::subscriber::set_default(tracing_subscriber::registry().with(
            ImportCheckpoint {
                name: "insert_new_contacts",
                reached,
            },
        ));
        tracing::callsite::rebuild_interest_cache();
        let commit = repo.commit(
            &owner,
            input.id,
            &entry.key,
            imported_message,
            &references,
            ImportReceiptKind::Job,
        );
        // The import must pass the link lock and wait on this transaction's
        // contact key. FOR UPDATE would block earlier on its FK key-share.
        let finish_contact_writer = async {
            tokio::time::timeout(
                std::time::Duration::from_secs(10),
                checkpoint.wait_for(|count| *count > 0),
            )
            .await??;
            sqlx::query!(
                "INSERT INTO email_contacts (id,link_id,email_address) VALUES ($1,$2,'concurrent@example.invalid')",
                Uuid::now_v7(), target
            )
            .execute(&mut *concurrent)
            .await?;
            concurrent.commit().await?;
            Ok::<_, anyhow::Error>(())
        };
        let (imported, writer) = tokio::join!(commit, finish_contact_writer);
        writer?;
        let ImportUploadReceipt::Job(imported) = imported? else {
            anyhow::bail!("expected the full import job");
        };
        assert_eq!(imported.counts.imported, 1);
        assert_eq!(imported.counts.pending, 1);
        Ok(())
    }

    #[sqlx::test(
        migrator = "ROX_DB_MIGRATIONS",
        fixtures(path = "../../../../fixtures", scripts("email_message"))
    )]
    async fn historical_import_get_and_list_read_one_snapshot(
        pool: Pool<Postgres>,
    ) -> anyhow::Result<()> {
        use tracing_subscriber::layer::SubscriberExt;
        let owner = inbox_owner(&pool).await;
        let target = Uuid::now_v7();
        sqlx::query!(r#"INSERT INTO email_links (id,rox_id,fusionauth_user_id,email_address,provider,is_sync_active,is_primary)
            VALUES ($1,$2,'fa-user-1','archive@example.invalid','ROX',false,false)"#, target, owner.as_ref()).execute(&pool).await?;
        let repo = EmailPgRepo::new(
            pool.clone(),
            Arc::new(entity_access_outbound::PgAccessRepository::new(
                pool.clone(),
            )),
        );
        for list in [false, true] {
            let input = manifest(target);
            ImportRepository::create(&repo, &owner, &input).await?;
            repo.control(&owner, input.id, ImportAction::Start).await?;
            let mut writer = pool.begin().await?;
            sqlx::query!("LOCK TABLE email_import_items IN ACCESS EXCLUSIVE MODE")
                .execute(&mut *writer)
                .await?;
            let (reached, mut checkpoint) = tokio::sync::watch::channel(0);
            let _guard = tracing::subscriber::set_default(tracing_subscriber::registry().with(
                ImportCheckpoint {
                    name: "assemble_mail_import",
                    reached,
                },
            ));
            tracing::callsite::rebuild_interest_cache();
            let read = async {
                if list {
                    ImportRepository::list(&repo, &owner, None)
                        .await?
                        .items
                        .into_iter()
                        .find(|job| job.id == input.id)
                        .ok_or(ImportError::NotFound)
                } else {
                    ImportRepository::get(&repo, &owner, input.id).await
                }
            };
            // The first SELECT has read the running job. Hold the receipt
            // SELECT while a writer commits a terminal state and item rows.
            let complete_after_job_read = async {
                tokio::time::timeout(
                    std::time::Duration::from_secs(10),
                    checkpoint.wait_for(|count| *count > 0),
                )
                .await??;
                sqlx::query!(
                    "UPDATE email_import_items SET state = 'failed',error = 'invalid_mime' WHERE job_id = $1",
                    input.id
                )
                .execute(&mut *writer).await?;
                sqlx::query!(
                    "UPDATE email_import_jobs SET state = 'completed',updated_at = now() WHERE id = $1",
                    input.id
                )
                .execute(&mut *writer)
                .await?;
                writer.commit().await?;
                Ok::<_, anyhow::Error>(())
            };
            let (snapshot, completed) = tokio::join!(read, complete_after_job_read);
            completed?;
            let snapshot = snapshot?;
            assert_eq!(snapshot.state, ImportState::Running);
            assert_eq!((snapshot.counts.pending, snapshot.counts.failed), (2, 0));
            let current = ImportRepository::get(&repo, &owner, input.id).await?;
            assert_eq!(current.state, ImportState::Completed);
            assert_eq!((current.counts.pending, current.counts.failed), (0, 2));
        }

        // Reuse the owned inbox for tied creation dates, hidden raw pages, and
        // an unfinished job that lies beyond the first twenty jobs.
        sqlx::query!(
            "DELETE FROM email_import_jobs WHERE target_link_id = $1",
            target
        )
        .execute(&pool)
        .await?;
        let hidden_target = Uuid::now_v7();
        sqlx::query!(r#"INSERT INTO email_links (id,rox_id,fusionauth_user_id,email_address,provider,is_sync_active,is_primary)
            VALUES ($1,$2,'fa-user-1','hidden-archive@example.invalid','ROX',false,false)"#, hidden_target, owner.as_ref()).execute(&pool).await?;
        let mut ids = Vec::new();
        for ordinal in 0..21 {
            let mut input = manifest(if ordinal == 0 { target } else { hidden_target });
            input.id = Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_0000 + ordinal);
            ImportRepository::create(&repo, &owner, &input).await?;
            if ordinal != 0 {
                repo.control(&owner, input.id, ImportAction::Cancel).await?;
            }
            ids.push(input.id);
        }
        let created = Utc.with_ymd_and_hms(2020, 1, 1, 0, 0, 0).unwrap();
        sqlx::query!(
            "UPDATE email_import_jobs SET created_at = $1 WHERE owner_id = $2",
            created,
            owner.as_ref()
        )
        .execute(&pool)
        .await?;
        let first = ImportRepository::list(&repo, &owner, None).await?;
        assert_eq!(
            first.items.iter().map(|job| job.id).collect::<Vec<_>>(),
            ids[1..].iter().rev().copied().collect::<Vec<_>>()
        );
        let cursor = first
            .next_cursor
            .ok_or_else(|| anyhow::anyhow!("missing older page"))?;
        assert_eq!((cursor.created_at, cursor.id), (created, ids[1]));
        let older = ImportRepository::list(&repo, &owner, Some(&cursor)).await?;
        assert_eq!(older.items.len(), 1);
        assert_eq!(
            (older.items[0].id, older.items[0].state),
            (ids[0], ImportState::Planned)
        );
        assert!(older.next_cursor.is_none());

        sqlx::query!(
            "UPDATE email_links SET disconnect_requested_at = now() WHERE id = $1",
            hidden_target
        )
        .execute(&pool)
        .await?;
        let hidden = ImportRepository::list(&repo, &owner, None).await?;
        assert!(hidden.items.is_empty());
        assert_eq!(hidden.next_cursor.as_ref(), Some(&cursor));
        let older = ImportRepository::list(&repo, &owner, hidden.next_cursor.as_ref()).await?;
        assert_eq!(older.items.len(), 1);
        assert_eq!(older.items[0].id, ids[0]);
        assert!(older.next_cursor.is_none());
        let stranger = RoxUserIdStr::try_from_email("stranger@example.invalid")?;
        for position in [None, Some(&cursor)] {
            let foreign = ImportRepository::list(&repo, &stranger, position).await?;
            assert!(foreign.items.is_empty());
            assert!(foreign.next_cursor.is_none());
        }
        sqlx::query!("DELETE FROM email_import_jobs WHERE id = $1", cursor.id)
            .execute(&pool)
            .await?;
        let after_deletion = ImportRepository::list(&repo, &owner, Some(&cursor)).await?;
        assert_eq!(after_deletion.items.len(), 1);
        assert_eq!(after_deletion.items[0].id, ids[0]);
        assert!(after_deletion.next_cursor.is_none());
        Ok(())
    }

    #[sqlx::test(
        migrator = "ROX_DB_MIGRATIONS",
        fixtures(path = "../../../../fixtures", scripts("email_message"))
    )]
    async fn historical_import_reports_permanent_failures_and_retries_transient_uploads(
        pool: Pool<Postgres>,
    ) -> anyhow::Result<()> {
        let owner = inbox_owner(&pool).await;
        let target = Uuid::now_v7();
        sqlx::query!(r#"INSERT INTO email_links (id,rox_id,fusionauth_user_id,email_address,provider,is_sync_active,is_primary)
            VALUES ($1,$2,'fa-user-1','archive@example.invalid','ROX',false,false)"#, target, owner.as_ref()).execute(&pool).await?;
        let repo = EmailPgRepo::new(
            pool.clone(),
            Arc::new(entity_access_outbound::PgAccessRepository::new(
                pool.clone(),
            )),
        );
        let input = manifest(target);
        ImportRepository::create(&repo, &owner, &input).await?;
        repo.control(&owner, input.id, ImportAction::Start).await?;
        for code in ["integrity_mismatch", "storage_unavailable", "busy"] {
            repo.failed(&owner, input.id, "first", code, ImportItemState::Pending)
                .await?;
            let retryable = ImportRepository::get(&repo, &owner, input.id).await?;
            assert_eq!(retryable.state, ImportState::Running);
            assert_eq!(retryable.counts.pending, 2);
            assert_eq!(retryable.counts.failed, 0);
            assert_eq!(retryable.entries[0].error.as_deref(), Some(code));
        }
        repo.failed(
            &owner,
            input.id,
            "first",
            "invalid_mime",
            ImportItemState::Failed,
        )
        .await?;
        let partial = ImportRepository::get(&repo, &owner, input.id).await?;
        assert_eq!(partial.state, ImportState::Running);
        assert_eq!(partial.counts.failed, 1);
        let entry = &input.entries[1];
        let references = blobs(&input, entry);
        repo.stage(
            &owner,
            input.id,
            &entry.key,
            &references,
            ImportReceiptKind::Job,
        )
        .await?;
        let ImportUploadReceipt::Job(completed) = repo
            .commit(
                &owner,
                input.id,
                &entry.key,
                message(&input, entry),
                &references,
                ImportReceiptKind::Job,
            )
            .await?
        else {
            anyhow::bail!("expected the full import job");
        };
        assert_eq!(completed.state, ImportState::Completed);
        assert_eq!(
            (
                completed.counts.imported,
                completed.counts.failed,
                completed.counts.pending
            ),
            (1, 1, 0)
        );
        assert!(completed.entries[0].message_id.is_none());
        Ok(())
    }

    fn keyed(target: Uuid, keys: &[&str], after_uid: u32, last_uid: u32) -> CreateImport {
        let mut input = manifest(target);
        let template = input.entries[0].clone();
        input.entries = keys
            .iter()
            .map(|key| ImportEntry {
                key: (*key).into(),
                folders: vec!["Inbox".into()],
                is_starred: false,
                ..template.clone()
            })
            .collect();
        input.source = Some(ImportSource {
            key: "source-a".into(),
            folders: vec![ImportSourceFolder {
                folder: "inbox".into(),
                uidvalidity: 7,
                last_uid,
                after_uid,
            }],
        });
        input
    }

    async fn import_pending(
        repo: &EmailPgRepo,
        owner: &RoxUserIdStr<'static>,
        input: &CreateImport,
    ) -> anyhow::Result<ImportJob> {
        let job = repo.control(owner, input.id, ImportAction::Start).await?;
        for (entry, item) in input.entries.iter().zip(&job.entries) {
            if item.state != ImportItemState::Pending {
                continue;
            }
            let references = blobs(input, entry);
            repo.stage(owner, input.id, &entry.key, &references, ImportReceiptKind::Item)
                .await?;
            let mut imported = message(input, entry);
            imported.is_starred = entry.is_starred;
            repo.commit(
                owner,
                input.id,
                &entry.key,
                imported,
                &references,
                ImportReceiptKind::Item,
            )
            .await?;
        }
        Ok(ImportRepository::get(repo, owner, input.id).await?)
    }

    #[sqlx::test(
        migrator = "ROX_DB_MIGRATIONS",
        fixtures(path = "../../../../fixtures", scripts("email_message"))
    )]
    async fn historical_import_catch_up_skips_imported_occurrences_and_rollback_keeps_changed_mail(
        pool: Pool<Postgres>,
    ) -> anyhow::Result<()> {
        let owner = inbox_owner(&pool).await;
        let target = Uuid::now_v7();
        sqlx::query!(r#"INSERT INTO email_links (id,rox_id,fusionauth_user_id,email_address,provider,is_sync_active,is_primary)
            VALUES ($1,$2,'fa-user-1','archive@example.invalid','ROX',false,false)"#, target, owner.as_ref()).execute(&pool).await?;
        let repo = EmailPgRepo::new(
            pool.clone(),
            Arc::new(entity_access_outbound::PgAccessRepository::new(
                pool.clone(),
            )),
        );
        let messages = || async {
            sqlx::query_scalar!(
                r#"SELECT count(*) AS "count!" FROM email_messages WHERE link_id = $1"#,
                target
            )
            .fetch_one(&pool)
            .await
        };

        let first = keyed(target, &["k1", "k2"], 0, 2);
        ImportRepository::create(&repo, &owner, &first).await?;
        let first_job = import_pending(&repo, &owner, &first).await?;
        assert_eq!(first_job.state, ImportState::Completed);
        assert_eq!(messages().await?, 2);
        let cursor = repo.source_cursor(&owner, target, "source-a").await?;
        assert_eq!(cursor.folders, first.source.as_ref().unwrap().folders);

        // A catch-up of the same source imports only the three new occurrences.
        let catch_up = keyed(target, &["k1", "k2", "k3", "k4", "k5"], 2, 5);
        let planned = ImportRepository::create(&repo, &owner, &catch_up).await?;
        assert_eq!((planned.counts.duplicates, planned.counts.pending), (2, 3));
        let done = import_pending(&repo, &owner, &catch_up).await?;
        assert_eq!(done.state, ImportState::Completed);
        assert_eq!(messages().await?, 5);
        assert_eq!(done.entries[0].message_id, first_job.entries[0].message_id);
        assert_eq!(
            repo.source_cursor(&owner, target, "source-a").await?.folders[0].last_uid,
            5
        );

        // The owner labels one created message and stars another.
        let k3 = done.entries[2].message_id.unwrap();
        let k4 = done.entries[3].message_id.unwrap();
        let k5 = done.entries[4].message_id.unwrap();
        let work = Uuid::now_v7();
        sqlx::query!(
            "INSERT INTO email_labels (id,link_id,provider_label_id,name,type) VALUES ($1,$2,'Work','Work','User')",
            work,
            target
        )
        .execute(&pool)
        .await?;
        sqlx::query!(
            "INSERT INTO email_message_labels (message_id,label_id) VALUES ($1,$2)",
            k3,
            work
        )
        .execute(&pool)
        .await?;
        sqlx::query!("UPDATE email_messages SET is_starred = true WHERE id = $1", k4)
            .execute(&pool)
            .await?;
        // Reading is not a change.
        sqlx::query!("UPDATE email_messages SET is_read = true WHERE id = $1", k5)
            .execute(&pool)
            .await?;

        let stranger = RoxUserIdStr::try_from_email("stranger@example.invalid")?;
        assert!(repo.rollback(&stranger, catch_up.id, false).await.is_err());
        assert!(repo.rollback(&stranger, catch_up.id, true).await.is_err());
        let unfinished = keyed(target, &["k9"], 9);
        ImportRepository::create(&repo, &owner, &unfinished).await?;
        assert!(matches!(
            repo.rollback(&owner, unfinished.id, false).await,
            Err(ImportError::Conflict(_))
        ));

        let kept = vec![
            ImportRollbackKept {
                key: "k3".into(),
                message_id: k3,
            },
            ImportRollbackKept {
                key: "k4".into(),
                message_id: k4,
            },
        ];
        let preview = repo.rollback(&owner, catch_up.id, true).await?;
        assert!(preview.preview);
        assert_eq!((preview.removed, preview.duplicates), (1, 2));
        assert_eq!(preview.kept, kept);
        assert_eq!(messages().await?, 5, "a preview removes nothing");

        let report = repo.rollback(&owner, catch_up.id, false).await?;
        assert_eq!(report.state, ImportState::RolledBack);
        assert_eq!((report.removed, report.duplicates, report.already_deleted), (1, 2, 0));
        assert_eq!(report.kept, kept);
        assert_eq!(messages().await?, 4);
        let remaining = sqlx::query_scalar!(
            "SELECT id FROM email_messages WHERE link_id = $1 ORDER BY id",
            target
        )
        .fetch_all(&pool)
        .await?;
        let mut expected = vec![
            first_job.entries[0].message_id.unwrap(),
            first_job.entries[1].message_id.unwrap(),
            k3,
            k4,
        ];
        expected.sort_unstable();
        assert_eq!(remaining, expected, "pre-existing and changed mail stay");
        let threads = sqlx::query_scalar!(
            r#"SELECT count(*) AS "count!" FROM email_threads WHERE id = $1"#,
            done.entries[4].thread_id.unwrap()
        )
        .fetch_one(&pool)
        .await?;
        assert_eq!(threads, 0, "the removed message's thread is gone");
        let queued = sqlx::query_scalar!(
            r#"SELECT count(*) AS "count!" FROM email_draft_object_cleanup WHERE object_key LIKE $1"#,
            format!("mail-import/{}/k5/%", catch_up.id)
        )
        .fetch_one(&pool)
        .await?;
        assert_eq!(queued, 2, "the removed message's objects are queued for cleanup");

        let repeat = repo.rollback(&owner, catch_up.id, false).await?;
        assert_eq!(repeat, report, "a second rollback is a no-op");
        assert_eq!(messages().await?, 4);
        let rolled = ImportRepository::get(&repo, &owner, catch_up.id).await?;
        assert_eq!(
            rolled
                .entries
                .iter()
                .map(|item| item.rollback)
                .collect::<Vec<_>>(),
            [
                Some(ImportRollbackOutcome::KeptDuplicate),
                Some(ImportRollbackOutcome::KeptDuplicate),
                Some(ImportRollbackOutcome::KeptChanged),
                Some(ImportRollbackOutcome::KeptChanged),
                Some(ImportRollbackOutcome::Removed),
            ]
        );
        assert!(matches!(
            repo.control(&owner, catch_up.id, ImportAction::Start).await,
            Err(ImportError::Conflict(_))
        ));
        assert_eq!(
            repo.source_cursor(&owner, target, "source-a").await?.folders[0].last_uid,
            2,
            "a rolled-back range is read again"
        );

        // A removed occurrence is importable again; deleted mail is never revived.
        let deleted = first_job.entries[1].message_id.unwrap();
        sqlx::query!("DELETE FROM email_messages WHERE id = $1", deleted)
            .execute(&pool)
            .await?;
        let again = keyed(target, &["k2", "k5"], 2, 5);
        let planned = ImportRepository::create(&repo, &owner, &again).await?;
        assert_eq!((planned.counts.duplicates, planned.counts.pending), (1, 1));
        assert!(planned.entries[0].deleted && planned.entries[0].duplicate);
        let again = import_pending(&repo, &owner, &again).await?;
        assert_eq!(again.state, ImportState::Completed);
        assert_eq!(messages().await?, 4);
        assert_eq!(
            repo.source_cursor(&owner, target, "source-a").await?.folders[0].last_uid,
            5,
            "the reread range closes the gap"
        );

        let all_known = keyed(target, &["k1"], 5, 5);
        ImportRepository::create(&repo, &owner, &all_known).await?;
        let started = repo
            .control(&owner, all_known.id, ImportAction::Start)
            .await?;
        assert_eq!(
            started.state,
            ImportState::Completed,
            "a catch-up with nothing new completes when started"
        );
        Ok(())
    }
}

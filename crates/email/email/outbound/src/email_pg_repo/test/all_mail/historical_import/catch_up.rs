use super::*;
use email_core::mail_import::rollback::{ROLLBACK_BATCH, RemovedMessage};

type Owner = rox_user_id::user_id::RoxUserIdStr<'static>;

async fn archive(pool: &Pool<Postgres>) -> anyhow::Result<(EmailPgRepo, Owner, Uuid)> {
    let owner = inbox_owner(pool).await;
    let target = Uuid::now_v7();
    sqlx::query!(
        r#"INSERT INTO email_links (id,rox_id,fusionauth_user_id,email_address,provider,is_sync_active,is_primary)
        VALUES ($1,$2,'fa-user-1','archive@example.invalid','ROX',false,false)"#,
        target,
        owner.as_ref()
    )
    .execute(pool)
    .await?;
    let access = Arc::new(entity_access_outbound::PgAccessRepository::new(
        pool.clone(),
    ));
    Ok((EmailPgRepo::new(pool.clone(), access), owner, target))
}

/// Occurrences `keys` whose bytes differ unless `same_bytes` names one digest.
fn plan(target: Uuid, keys: &[&str], same_bytes: bool, reset: bool) -> CreateImport {
    let mut input = manifest(target);
    let template = input.entries[0].clone();
    input.entries = keys
        .iter()
        .map(|key| ImportEntry {
            key: (*key).into(),
            sha256: if same_bytes {
                template.sha256.clone()
            } else {
                format!("{:x}", Sha256::digest(key.as_bytes()))
            },
            ..template.clone()
        })
        .collect();
    input.source = Some(ImportSource {
        key: "a".repeat(64),
        kind: ImportSourceKind::Imap,
        reset,
        cursors: vec![ImportFolderCursor {
            folder: "b".repeat(64),
            uid_validity: 1 + u32::from(reset),
            last_uid: 3,
        }],
    });
    input
}

/// Start the job and upload what it still needs, as the importer does.
async fn run(repo: &EmailPgRepo, owner: &Owner, input: &CreateImport) -> anyhow::Result<ImportJob> {
    ImportRepository::create(repo, owner, input).await?;
    let mut job = repo.control(owner, input.id, ImportAction::Start).await?;
    for item in job.entries.clone() {
        if item.state == ImportItemState::Pending {
            let references = blobs(input, &item.entry);
            let kind = ImportReceiptKind::Item;
            repo.stage(owner, input.id, &item.entry.key, &references, kind)
                .await?;
            repo.commit(
                owner,
                input.id,
                &item.entry.key,
                message(input, &item.entry),
                &references,
                kind,
            )
            .await?;
        }
    }
    job = ImportRepository::get(repo, owner, input.id).await?;
    assert_eq!(job.state, ImportState::Completed);
    Ok(job)
}

async fn roll_back(
    repo: &EmailPgRepo,
    owner: &Owner,
    id: Uuid,
) -> Result<Vec<RemovedMessage>, ImportError> {
    let (mut after, mut removed) = (Some(0), Vec::new());
    while let Some(ordinal) = after {
        let batch = repo.rollback_batch(owner, id, ordinal).await?;
        removed.extend(batch.removed);
        after = batch.next;
    }
    Ok(removed)
}

fn message_id(job: &ImportJob, key: &str) -> Uuid {
    let item = job.entries.iter().find(|item| item.entry.key == key);
    item.and_then(|item| item.message_id).expect("imported")
}

async fn exists(pool: &Pool<Postgres>, id: Uuid) -> anyhow::Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM email_messages WHERE id = $1) AS "exists!""#,
        id
    )
    .fetch_one(pool)
    .await?)
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../../../../../fixtures", scripts("email_message"))
)]
async fn catch_up_imports_only_new_messages_and_its_rollback_keeps_the_earlier_ones(
    pool: Pool<Postgres>,
) -> anyhow::Result<()> {
    let (repo, owner, target) = archive(&pool).await?;
    let first = run(&repo, &owner, &plan(target, &["1", "2"], false, false)).await?;
    // The owner deletes one message; a catch-up must not bring it back.
    sqlx::query!(
        "DELETE FROM email_messages WHERE id = $1",
        message_id(&first, "2")
    )
    .execute(&pool)
    .await?;

    let input = plan(target, &["1", "2", "3", "4", "5"], false, false);
    let second = run(&repo, &owner, &input).await?;
    assert_eq!(
        (second.counts.imported, second.counts.already_present),
        (5, 2)
    );
    assert_eq!(message_id(&second, "1"), message_id(&first, "1"));
    assert!(second.entries[1].deleted);
    assert_eq!(second.source, input.source);
    // Services that predate catch-up reject unknown manifest fields.
    let leaked = sqlx::query_scalar!(
        r#"SELECT manifest ? 'source' AS "leaked!" FROM email_import_jobs WHERE id = $1"#,
        input.id
    )
    .fetch_one(&pool)
    .await?;
    assert!(!leaked);
    // A repeated create is the same job; a different source is not.
    ImportRepository::create(&repo, &owner, &input).await?;
    let mut other = input.clone();
    other.source = None;
    assert!(matches!(
        ImportRepository::create(&repo, &owner, &other).await,
        Err(ImportError::Conflict(_))
    ));

    let preview = repo.rollback_report(&owner, input.id).await?;
    assert_eq!((preview.removable, preview.already_present), (3, 2));
    assert!(preview.kept.is_empty() && preview.rolled_back_at.is_none());
    let source_keys = sqlx::query_scalar!(
        "SELECT object_key FROM email_message_source_blobs WHERE message_id = $1",
        message_id(&second, "3")
    )
    .fetch_all(&pool)
    .await?;
    let removed = roll_back(&repo, &owner, input.id).await?;
    let mut ids: Vec<_> = removed.iter().map(|message| message.message_id).collect();
    ids.sort();
    let mut expected: Vec<_> = ["3", "4", "5"].map(|key| message_id(&second, key)).into();
    expected.sort();
    assert_eq!(ids, expected);
    assert_eq!(
        removed[0].provider_message_id,
        format!("import:{}:3", input.id)
    );
    assert!(exists(&pool, message_id(&first, "1")).await?);
    let threads: Vec<_> = removed.iter().map(|message| message.thread_id).collect();
    let left = sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM email_threads WHERE id = ANY($1)"#,
        &threads
    )
    .fetch_one(&pool)
    .await?;
    assert_eq!(left, 0, "an emptied conversation goes with its message");
    let queued = sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM email_draft_object_cleanup WHERE object_key = ANY($1)"#,
        &source_keys
    )
    .fetch_one(&pool)
    .await?;
    assert_eq!(queued, 1, "the stored original is queued for deletion");

    let report = repo.rollback_report(&owner, input.id).await?;
    assert_eq!((report.removable, report.removed), (0, 3));
    assert!(report.rolled_back_at.is_some());
    assert!(roll_back(&repo, &owner, input.id).await?.is_empty());
    assert_eq!(repo.rollback_report(&owner, input.id).await?, report);

    // What a rollback removed can be imported again.
    let third = run(&repo, &owner, &plan(target, &["1", "3"], false, false)).await?;
    assert_eq!(
        (third.counts.imported, third.counts.already_present),
        (2, 1)
    );
    assert!(exists(&pool, message_id(&third, "3")).await?);
    Ok(())
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../../../../../fixtures", scripts("email_message"))
)]
async fn rollback_keeps_and_reports_messages_changed_after_the_import(
    pool: Pool<Postgres>,
) -> anyhow::Result<()> {
    let (repo, owner, target) = archive(&pool).await?;
    let keys = [
        "read",
        "moved",
        "starred",
        "trashed",
        "replied",
        "answered",
        "forwarded",
        "mentioned",
        "deleted",
        "plain",
    ];
    let input = plan(target, &keys, false, false);
    ImportRepository::create(&repo, &owner, &input).await?;
    assert!(matches!(
        roll_back(&repo, &owner, input.id).await,
        Err(ImportError::Conflict(_))
    ));
    let job = run(&repo, &owner, &input).await?;
    let id = |key: &str| message_id(&job, key);
    let thread = |key: &str| {
        let item = job.entries.iter().find(|item| item.entry.key == key);
        item.and_then(|item| item.thread_id).expect("imported")
    };

    sqlx::query!(
        "UPDATE email_messages SET is_read = true WHERE id = $1",
        id("read")
    )
    .execute(&pool)
    .await?;
    sqlx::query!(
        "DELETE FROM email_message_labels WHERE message_id = $1",
        id("moved")
    )
    .execute(&pool)
    .await?;
    sqlx::query!(
        "UPDATE email_messages SET is_starred = false WHERE id = $1",
        id("starred")
    )
    .execute(&pool)
    .await?;
    sqlx::query!(
        r#"WITH label AS (
            INSERT INTO email_labels (id,link_id,provider_label_id,name,type)
            VALUES ($1,$2,'TRASH','TRASH','System') RETURNING id
        ) INSERT INTO email_message_labels (message_id,label_id) SELECT $3,id FROM label"#,
        Uuid::now_v7(),
        target,
        id("trashed")
    )
    .execute(&pool)
    .await?;
    // A reply in the conversation, and a draft elsewhere that answers one.
    for (reply_thread, answers) in [
        (thread("replied"), None),
        (Uuid::now_v7(), Some(id("answered"))),
    ] {
        sqlx::query!(
            "INSERT INTO email_threads (id,link_id) VALUES ($1,$2) ON CONFLICT DO NOTHING",
            reply_thread,
            target
        )
        .execute(&pool)
        .await?;
        sqlx::query!(
            "INSERT INTO email_messages (id,thread_id,link_id,is_draft,replying_to_id) VALUES ($1,$2,$3,true,$4)",
            Uuid::now_v7(),
            reply_thread,
            target,
            answers
        )
        .execute(&pool)
        .await?;
    }
    let forward = Uuid::now_v7();
    sqlx::query!(
        r#"WITH thread AS (INSERT INTO email_threads (id,link_id) VALUES ($1,$2) RETURNING id)
        INSERT INTO email_messages (id,thread_id,link_id,is_draft) SELECT $1,id,$2,true FROM thread"#,
        forward,
        target
    )
    .execute(&pool)
    .await?;
    sqlx::query!(
        "INSERT INTO email_attachments_fwd (message_id,attachment_id) SELECT $1,id FROM email_attachments WHERE message_id = $2",
        forward,
        id("forwarded")
    )
    .execute(&pool)
    .await?;
    sqlx::query!(
        r#"INSERT INTO comms_entity_mentions (entity_type,entity_id,source_entity_type,source_entity_id)
        VALUES ('email_thread',$1,'message','synthetic')"#,
        thread("mentioned").to_string()
    )
    .execute(&pool)
    .await?;
    sqlx::query!("DELETE FROM email_messages WHERE id = $1", id("deleted"))
        .execute(&pool)
        .await?;

    let kept = [
        "moved",
        "starred",
        "trashed",
        "replied",
        "answered",
        "forwarded",
        "mentioned",
    ];
    let names = |report: &ImportRollbackReport| -> Vec<String> {
        report.kept.iter().map(|kept| kept.key.clone()).collect()
    };
    let preview = repo.rollback_report(&owner, input.id).await?;
    assert_eq!((preview.removable, preview.already_deleted), (2, 1));
    assert_eq!(names(&preview), kept);
    let removed = roll_back(&repo, &owner, input.id).await?;
    let removed: Vec<_> = removed.iter().map(|message| message.message_id).collect();
    assert_eq!(removed, [id("read"), id("plain")]);
    for key in kept {
        assert!(exists(&pool, id(key)).await?, "{key}");
    }
    let report = repo.rollback_report(&owner, input.id).await?;
    assert_eq!(names(&report), kept);
    assert_eq!((report.removed, report.already_deleted), (2, 1));

    // The decision is final: undoing the change does not remove the message.
    sqlx::query!(
        "UPDATE email_messages SET is_starred = true WHERE id = $1",
        id("starred")
    )
    .execute(&pool)
    .await?;
    assert!(roll_back(&repo, &owner, input.id).await?.is_empty());
    assert!(exists(&pool, id("starred")).await?);
    let again = run(&repo, &owner, &plan(target, &["starred"], false, false)).await?;
    assert_eq!(again.counts.already_present, 1);
    Ok(())
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../../../../../fixtures", scripts("email_message"))
)]
async fn rollback_keeps_messages_a_later_catch_up_refers_to(
    pool: Pool<Postgres>,
) -> anyhow::Result<()> {
    let (repo, owner, target) = archive(&pool).await?;
    let input = plan(target, &["1", "2"], false, false);
    let first = run(&repo, &owner, &input).await?;
    let later = plan(target, &["2", "3"], false, false);
    assert_eq!(run(&repo, &owner, &later).await?.counts.already_present, 1);

    let preview = repo.rollback_report(&owner, input.id).await?;
    assert_eq!((preview.removable, preview.kept.len()), (1, 1));
    assert_eq!(preview.kept[0].message_id, message_id(&first, "2"));
    let removed = roll_back(&repo, &owner, input.id).await?;
    let removed: Vec<_> = removed.iter().map(|message| message.message_id).collect();
    assert_eq!(removed, [message_id(&first, "1")]);
    let later = ImportRepository::get(&repo, &owner, later.id).await?;
    assert!(later.entries.iter().all(|item| !item.deleted));

    // A catch-up that was taken back itself no longer holds the message.
    let input = plan(target, &["4"], false, false);
    let first = run(&repo, &owner, &input).await?;
    let later = plan(target, &["4"], false, false);
    run(&repo, &owner, &later).await?;
    assert!(roll_back(&repo, &owner, later.id).await?.is_empty());
    assert_eq!(roll_back(&repo, &owner, input.id).await?.len(), 1);
    assert!(!exists(&pool, message_id(&first, "4")).await?);
    Ok(())
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../../../../../fixtures", scripts("email_message"))
)]
async fn rollback_is_owner_only_and_resumes_between_batches(
    pool: Pool<Postgres>,
) -> anyhow::Result<()> {
    let (repo, owner, target) = archive(&pool).await?;
    let total = usize::try_from(ROLLBACK_BATCH)? + 1;
    let keys: Vec<String> = (0..total).map(|key| key.to_string()).collect();
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    let input = plan(target, &keys, false, false);
    run(&repo, &owner, &input).await?;
    let stranger = rox_user_id::user_id::RoxUserIdStr::try_from_email("stranger@example.invalid")?;
    assert!(matches!(
        repo.rollback_report(&stranger, input.id).await,
        Err(ImportError::NotFound)
    ));
    assert!(matches!(
        repo.rollback_batch(&stranger, input.id, 0).await,
        Err(ImportError::NotFound)
    ));
    let first = repo.rollback_batch(&owner, input.id, 0).await?;
    assert_eq!(first.removed.len(), total - 1);
    assert!(first.next.is_some());
    // The caller stopped here. A repeat from the start removes only the rest.
    let partial = repo.rollback_report(&owner, input.id).await?;
    assert_eq!((partial.removable, partial.rolled_back_at), (1, None));
    assert_eq!(roll_back(&repo, &owner, input.id).await?.len(), 1);

    sqlx::query!(
        "UPDATE email_links SET deleting_at = now() WHERE id = $1",
        target
    )
    .execute(&pool)
    .await?;
    assert!(repo.rollback_batch(&owner, input.id, 0).await.is_err());
    Ok(())
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../../../../../fixtures", scripts("email_message"))
)]
async fn a_folder_reset_pairs_equal_messages_one_to_one(
    pool: Pool<Postgres>,
) -> anyhow::Result<()> {
    let (repo, owner, target) = archive(&pool).await?;
    // Two occurrences hold the same bytes in the same folder.
    let first = run(
        &repo,
        &owner,
        &plan(target, &["old-1", "old-2"], true, false),
    )
    .await?;
    let mut input = plan(target, &["new-1", "new-2", "new-3", "new-4"], true, true);
    input.entries[3].folders = vec!["Elsewhere".into()];
    let second = run(&repo, &owner, &input).await?;
    assert_eq!(second.counts.already_present, 2);
    assert_eq!(message_id(&second, "new-1"), message_id(&first, "old-1"));
    assert_eq!(message_id(&second, "new-2"), message_id(&first, "old-2"));
    assert_eq!(roll_back(&repo, &owner, input.id).await?.len(), 2);
    assert!(exists(&pool, message_id(&first, "old-2")).await?);
    Ok(())
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../../../../../fixtures", scripts("email_message"))
)]
async fn overlapping_jobs_create_each_occurrence_once(pool: Pool<Postgres>) -> anyhow::Result<()> {
    let (repo, owner, target) = archive(&pool).await?;
    let (left, right) = (
        plan(target, &["1"], false, false),
        plan(target, &["1"], false, false),
    );
    let kind = ImportReceiptKind::Item;
    let mut staged = Vec::new();
    for input in [&left, &right] {
        ImportRepository::create(&repo, &owner, input).await?;
        repo.control(&owner, input.id, ImportAction::Start).await?;
        let references = blobs(input, &input.entries[0]);
        repo.stage(&owner, input.id, "1", &references, kind).await?;
        staged.push(references);
    }
    for (input, references) in [&left, &right].into_iter().zip(&staged) {
        repo.commit(
            &owner,
            input.id,
            "1",
            message(input, &input.entries[0]),
            references,
            kind,
        )
        .await?;
    }
    let left = ImportRepository::get(&repo, &owner, left.id).await?;
    let right = ImportRepository::get(&repo, &owner, right.id).await?;
    assert_eq!(right.state, ImportState::Completed);
    assert!(right.entries[0].already_present && !left.entries[0].already_present);
    assert_eq!(message_id(&left, "1"), message_id(&right, "1"));
    // The losing upload keeps its delayed reservation, so its objects expire.
    let reserved: Vec<_> = staged[1].iter().map(|blob| blob.key.clone()).collect();
    let queued = sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM email_draft_object_cleanup WHERE object_key = ANY($1)"#,
        &reserved
    )
    .fetch_one(&pool)
    .await?;
    assert_eq!(queued, 2);
    // Without a source the manifest behaves as before: equal keys are unrelated.
    let mut plain = plan(target, &["1"], false, false);
    plain.source = None;
    let plain = run(&repo, &owner, &plain).await?;
    assert_ne!(message_id(&plain, "1"), message_id(&left, "1"));
    Ok(())
}

//! A search for the word in the searcher's own mail domain (`example` for
//! `ana@example.com`) finds what is named or written with that word. Every
//! message of the inbox carries the domain in an address, so matching it there
//! would fill the pages with the newest mail and push everything else off
//! them.

use anyhow::bail;
use opensearch::{DeleteByQueryParts, OpenSearch};
use opensearch_client::{
    OpensearchClient,
    date_format::EpochMillis,
    search::{
        documents::DocumentSearchMode,
        unified::{UnifiedDocumentSearchArgs, UnifiedEmailSearchArgs, UnifiedSearchArgs},
    },
    upsert::{document::UpsertDocumentArgs, email::UpsertEmailArgs},
};
use opensearch_types::OpenSearchEntityType;
use uuid::Uuid;

use crate::{
    OTHER, SEARCH_INDICES, UPDATED_AT_MILLIS, VIEWER, count_documents, refresh, test_clients,
};

const EMAILS: &str = "emails";
const DOCUMENTS: &str = "documents";
const LINK: &str = "5ea4c400-0000-4000-8000-00000000a1a1";
/// The domain of the searcher's own inbox.
const OWN_DOMAIN: &[&str] = &["example.com"];
const PAGE_SIZE: u32 = 100;
/// More newer messages than a page holds, none of which says the word.
const ROUTINE_MESSAGES: u128 = 150;
const DAY_MILLIS: i64 = 86_400_000;

const NAMED: Uuid = document(1);
const WRITTEN: Uuid = document(2);
const SOMEONE_ELSES: Uuid = document(3);
const SUBJECT: Uuid = thread(1_000);
const SENDER_NAME: Uuid = thread(1_001);
const LOCAL_PART: Uuid = thread(1_002);
const OTHER_DOMAIN: Uuid = thread(1_003);

const fn document(n: u128) -> Uuid {
    Uuid::from_u128(0x5ea4_c400_0000_4000_8000_0000_000a_0000 + n)
}

const fn thread(n: u128) -> Uuid {
    Uuid::from_u128(0x5ea4_c400_0000_4000_8000_0000_000b_0000 + n)
}

fn threads() -> Vec<String> {
    (0..ROUTINE_MESSAGES)
        .map(thread)
        .chain([SUBJECT, SENDER_NAME, LOCAL_PART, OTHER_DOMAIN])
        .map(|id| id.to_string())
        .collect()
}

fn seeded() -> [(&'static str, Vec<String>); 2] {
    [
        (EMAILS, threads()),
        (
            DOCUMENTS,
            [NAMED, WRITTEN, SOMEONE_ELSES]
                .map(|id| id.to_string())
                .to_vec(),
        ),
    ]
}

#[tokio::test]
async fn the_searchers_own_domain_does_not_match_all_their_mail() -> anyhow::Result<()> {
    let _one_at_a_time = SEARCH_INDICES.lock().await;
    let (client, raw, url) = test_clients()?;
    for (index, entities) in seeded() {
        let others = serde_json::json!({ "bool": { "must_not": [
            { "terms": { "entity_id": entities } }
        ] } });
        let others = count_documents(&raw, index, others).await?;
        if others != 0 {
            bail!("`{index}` at {url} holds {others} documents this test did not write");
        }
    }

    let result = seed_and_search(&client, &raw).await;
    let removed = remove(&raw).await;
    let failures = result?;
    removed?;
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Ok(())
}

async fn seed_and_search(
    client: &OpensearchClient,
    raw: &OpenSearch,
) -> anyhow::Result<Vec<String>> {
    let now = UPDATED_AT_MILLIS;
    let old = now - 30 * DAY_MILLIS;
    let mut emails = (0..ROUTINE_MESSAGES)
        .map(|n| {
            let sent = now - i64::try_from(n)?;
            email(
                thread(n),
                ("Bo Chen", "bo@example.com"),
                "Lunch on Friday",
                sent,
            )
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    emails.push(email(
        SUBJECT,
        ("Bo Chen", "bo@example.com"),
        "Example roadmap",
        old,
    )?);
    emails.push(email(
        SENDER_NAME,
        ("Example Team", "team@probe.test"),
        "Weekly digest",
        old,
    )?);
    emails.push(email(
        LOCAL_PART,
        ("Cy Diaz", "example@probe.test"),
        "Weekly digest",
        old,
    )?);
    emails.push(email(
        OTHER_DOMAIN,
        ("Di Eve", "di@probe.test"),
        "Weekly digest",
        old,
    )?);
    // Email writes are fenced by version, as the other email tests explain.
    let version = u64::try_from(chrono::Utc::now().timestamp_micros())?;
    let writes = client
        .write_email_documents(version, &emails, &[], None)
        .await?;
    if writes.refused_stale > 0 {
        bail!("the index refused {} seeded messages", writes.refused_stale);
    }
    let chunks = [
        document_args(NAMED, "Example", "Plans for the year.", VIEWER, old)?,
        document_args(WRITTEN, "Notes", "What Example does next.", VIEWER, old)?,
        document_args(SOMEONE_ELSES, "Example", "Not shared.", OTHER, now)?,
    ];
    client.bulk_upsert_documents(&chunks, None).await?;
    for (index, _) in seeded() {
        refresh(raw, index).await?;
    }

    let mut failures = Vec::new();
    // The word alone, however it is cased, finds what says it.
    let says_it = [NAMED, WRITTEN, SUBJECT, SENDER_NAME, LOCAL_PART];
    for match_type in ["partial", "exact"] {
        for word in ["Example", "example"] {
            let found = search(client, OWN_DOMAIN, &[word], match_type).await?;
            failures.extend(compare(word, found, &says_it));
        }
    }
    // Leaving the word out leaves out the mail that says it, not all of it.
    let found = search_mail_without(client, "example").await?;
    failures.extend(expect_full_page("-example", &found));

    // Someone whose own domain is another finds the mail by its address.
    let found = search(client, &["probe.test"], &["example"], "partial").await?;
    failures.extend(expect_full_page("example, from another domain", &found));
    // A typed domain still names addresses.
    let found = search(client, OWN_DOMAIN, &["probe.test"], "partial").await?;
    let from_there = [SENDER_NAME, LOCAL_PART, OTHER_DOMAIN];
    failures.extend(compare("probe.test", found, &from_there));
    let found = search(client, OWN_DOMAIN, &["@example.com"], "partial").await?;
    failures.extend(expect_full_page("@example.com", &found));
    // Beside another word it narrows to addresses that hold both.
    let found = search(client, OWN_DOMAIN, &["bo", "example"], "partial").await?;
    failures.extend(expect_full_page("bo example", &found));
    Ok(failures)
}

fn compare(search: &str, mut found: Vec<Uuid>, expected: &[Uuid]) -> Option<String> {
    let mut expected = expected.to_vec();
    expected.sort();
    found.sort();
    let missing = expected.iter().filter(|id| !found.contains(id)).count();
    (found != expected).then(|| {
        format!(
            "{search}: expected {}, found {}, of which {missing} expected are missing",
            expected.len(),
            found.len()
        )
    })
}

fn expect_full_page(search: &str, found: &[Uuid]) -> Option<String> {
    let full = usize::try_from(PAGE_SIZE).is_ok_and(|size| found.len() == size);
    (!full).then(|| format!("{search}: {} hits, not a full page", found.len()))
}

async fn search_mail_without(client: &OpensearchClient, word: &str) -> anyhow::Result<Vec<Uuid>> {
    let (hits, _) = client
        .search_unified(UnifiedSearchArgs {
            user_id: VIEWER.to_string(),
            page_size: PAGE_SIZE,
            match_type: "partial".to_string(),
            search_indices: [OpenSearchEntityType::Emails].into(),
            excluded_terms: vec![word.to_string()],
            email_search_args: UnifiedEmailSearchArgs {
                terms: vec!["there".to_string()],
                inbox_link_ids: vec![LINK.to_string()],
                own_domains: OWN_DOMAIN.iter().map(|domain| domain.to_string()).collect(),
                ..Default::default()
            },
            ..Default::default()
        })
        .await?;
    Ok(hits.into_iter().map(|hit| hit.entity_id).collect())
}

async fn search(
    client: &OpensearchClient,
    own_domains: &[&str],
    terms: &[&str],
    match_type: &str,
) -> anyhow::Result<Vec<Uuid>> {
    let terms: Vec<String> = terms.iter().map(|term| term.to_string()).collect();
    let (hits, _) = client
        .search_unified(UnifiedSearchArgs {
            user_id: VIEWER.to_string(),
            page_size: PAGE_SIZE,
            match_type: match_type.to_string(),
            search_indices: [
                OpenSearchEntityType::Emails,
                OpenSearchEntityType::Documents,
            ]
            .into(),
            email_search_args: UnifiedEmailSearchArgs {
                terms: terms.clone(),
                inbox_link_ids: vec![LINK.to_string()],
                label_link_ids: vec![LINK.to_string()],
                own_domains: own_domains
                    .iter()
                    .map(|domain| domain.to_string())
                    .collect(),
                ..Default::default()
            },
            document_search_args: UnifiedDocumentSearchArgs {
                terms,
                mode: DocumentSearchMode::NameContent,
                ..Default::default()
            },
            ..Default::default()
        })
        .await?;
    Ok(hits.into_iter().map(|hit| hit.entity_id).collect())
}

fn email(
    thread: Uuid,
    sender: (&str, &str),
    subject: &str,
    sent_at_millis: i64,
) -> anyhow::Result<UpsertEmailArgs> {
    Ok(UpsertEmailArgs {
        thread_id: thread.to_string(),
        message_id: thread.to_string(),
        sender: sender.1.to_string(),
        sender_name: Some(sender.0.to_string()),
        reply_to: None,
        recipients: vec!["search-test-viewer@example.com".to_string()],
        recipient_names: vec!["Ana Lima".to_string()],
        cc: Vec::new(),
        cc_names: Vec::new(),
        bcc: Vec::new(),
        bcc_names: Vec::new(),
        labels: vec!["INBOX".to_string()],
        link_id: LINK.to_string(),
        user_id: VIEWER.to_string(),
        updated_at_millis: EpochMillis::new(sent_at_millis)?,
        subject: Some(subject.to_string()),
        sent_at_millis: Some(EpochMillis::new(sent_at_millis)?),
        content: "See you there.".to_string(),
        properties: Vec::new(),
    })
}

fn document_args(
    id: Uuid,
    name: &str,
    content: &str,
    owner: &str,
    updated_at_millis: i64,
) -> anyhow::Result<UpsertDocumentArgs> {
    Ok(UpsertDocumentArgs {
        document_id: id.to_string(),
        node_id: "1".to_string(),
        document_name: name.to_string(),
        file_type: "md".to_string(),
        owner_id: owner.to_string(),
        raw_content: None,
        content: content.to_string(),
        updated_at_millis: EpochMillis::new(updated_at_millis)?,
        sub_type: None,
        properties: Vec::new(),
        is_email_attachment: false,
    })
}

async fn remove(raw: &OpenSearch) -> anyhow::Result<()> {
    for (index, entities) in seeded() {
        refresh(raw, index).await?;
        raw.delete_by_query(DeleteByQueryParts::Index(&[index]))
            .refresh(true)
            .body(serde_json::json!({ "query": { "terms": { "entity_id": entities } } }))
            .send()
            .await?
            .error_for_status_code()?;
    }
    Ok(())
}

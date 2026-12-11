#![cfg(feature = "outbound")]
//! Integration tests T15 & T16 for switchable Rox storage provider (`S3` / `GoogleDrive`),
//! envelope AES-256-GCM encryption, owner verification, resumable upload recovery,
//! quota integration, legacy S3 compatibility, verified migration, and Drive write freeze (RX-10).
//!
//! All owner identities used here are strictly synthetic (`*.drive-test.example`).

use std::sync::Arc;

use chrono::Utc;
use documents::outbound::storage_provider::{
    CopyObjectRequest, DigestKind, DriveApiError, DriveErrorKind, DriveOwnerPolicy, DriveTransport,
    ENVELOPE_OVERHEAD_BYTES, EnvelopeCipher, GetObjectRequest, GetRangeRequest, GoogleDriveAdapter,
    HeadObjectRequest, HttpDriveTransport, InMemoryDriveTransport, InMemoryQuotaAdapter,
    InMemoryS3Backend, InMemoryStorageObjectRegistry, InjectedDriveFault, MigrateObjectRequest,
    OwnerKeyRing, PurgeObjectRequest, PutObjectRequest, RestoreObjectRequest,
    RoutedStorageProvider, S3ObjectBackend, StorageError, StorageObjectRegistry, StorageProvider,
    StorageProviderKind, TrashObjectRequest, WriteFreezeBehavior, sha256_hex,
};
use user_quota::storage_quota::{
    DEFAULT_PHYSICAL_POOL_ID, PhysicalPoolState, StorageOwner, StorageQuotaEngine,
};
use uuid::Uuid;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const TEST_EXPECTED_OWNER_EMAIL: &str = "owner@drive-test.example";
const TEST_EXPECTED_PERMISSION_ID: &str = "perm-owner-0001";
const TEST_INTRUDER_EMAIL: &str = "intruder@drive-test.example";
const TEST_INTRUDER_PERMISSION_ID: &str = "perm-intruder-9999";
const TEST_POOL_LIMIT_BYTES: i64 = 100_000_000_000;

struct TestHarness {
    provider: RoutedStorageProvider,
    drive_transport: Arc<InMemoryDriveTransport>,
    s3_backend: Arc<InMemoryS3Backend>,
    registry: Arc<InMemoryStorageObjectRegistry>,
    quota_engine: Arc<StorageQuotaEngine>,
}

fn build_harness(
    drive_owner_email: &str,
    drive_permission_id: &str,
    chunk_size_bytes: usize,
    freeze_behavior: WriteFreezeBehavior,
) -> TestHarness {
    let drive_transport = Arc::new(InMemoryDriveTransport::new(
        drive_owner_email,
        drive_permission_id,
        Some(TEST_POOL_LIMIT_BYTES),
        0,
    ));
    let s3_backend = Arc::new(InMemoryS3Backend::new());
    let registry = Arc::new(InMemoryStorageObjectRegistry::new());
    let pool = PhysicalPoolState::new_healthy(
        DEFAULT_PHYSICAL_POOL_ID,
        TEST_POOL_LIMIT_BYTES,
        0,
        1_000_000,
        Utc::now(),
    );
    let quota_engine = Arc::new(StorageQuotaEngine::new(pool));
    let quota_port = Arc::new(InMemoryQuotaAdapter::new(Arc::clone(&quota_engine)));

    let key_ring = Arc::new(OwnerKeyRing::new_ephemeral());
    let cipher = EnvelopeCipher::new(key_ring);
    let policy = DriveOwnerPolicy::new(
        TEST_EXPECTED_OWNER_EMAIL,
        TEST_EXPECTED_PERMISSION_ID,
        "test",
    )
    .with_pool(DEFAULT_PHYSICAL_POOL_ID, 1_000_000)
    .with_chunk_size(chunk_size_bytes)
    .with_max_retries(5);

    let drive_adapter = Arc::new(GoogleDriveAdapter::new(
        Arc::clone(&drive_transport) as Arc<dyn DriveTransport>,
        cipher,
        Arc::clone(&registry) as Arc<dyn StorageObjectRegistry>,
        policy,
    ));

    let provider = RoutedStorageProvider::new(
        StorageProviderKind::GoogleDrive,
        true,
        freeze_behavior,
        Arc::clone(&s3_backend) as Arc<dyn S3ObjectBackend>,
        Some(drive_adapter),
        Arc::clone(&registry) as Arc<dyn StorageObjectRegistry>,
        quota_port,
    );

    TestHarness {
        provider,
        drive_transport,
        s3_backend,
        registry,
        quota_engine,
    }
}

#[tokio::test]
async fn t15_wrong_oauth_owner_or_permission_id_writes_nothing() {
    let account_id = Uuid::now_v7();
    let owner = StorageOwner::account(account_id);
    let payload = b"sensitive-rox-document-must-never-land-on-foreign-drive".to_vec();

    // Case 1: Wrong emailAddress with matching permissionId -> OwnerMismatch, 0 folders, 0 files.
    let wrong_email = build_harness(
        TEST_INTRUDER_EMAIL,
        TEST_EXPECTED_PERMISSION_ID,
        64,
        WriteFreezeBehavior::FallbackToS3,
    );
    wrong_email.quota_engine.register_account(account_id);

    let err = wrong_email
        .provider
        .put_object(PutObjectRequest::new(
            owner,
            "doc-wrong-email",
            "v1",
            "text/markdown",
            payload.clone(),
        ))
        .await
        .expect_err("wrong email must be rejected before writing anything");
    assert!(matches!(err, StorageError::OwnerMismatch { .. }));
    assert_eq!(wrong_email.drive_transport.folder_count(), 0);
    assert_eq!(wrong_email.drive_transport.folder_create_calls(), 0);
    assert_eq!(wrong_email.drive_transport.file_count(), 0);
    assert_eq!(wrong_email.drive_transport.upload_init_calls(), 0);
    assert_eq!(wrong_email.registry.object_count(), 0);
    assert!(wrong_email.s3_backend.staging_keys().is_empty());
    let summary = wrong_email
        .quota_engine
        .personal_summary(account_id)
        .expect("account exists");
    assert_eq!(summary.used_bytes, 0);
    assert_eq!(summary.reserved_bytes, 0);

    // Case 2: Matching emailAddress (different case) with WRONG permissionId -> OwnerMismatch, 0 folders, 0 files.
    let wrong_perm = build_harness(
        "OWNER@DRIVE-TEST.EXAMPLE",
        TEST_INTRUDER_PERMISSION_ID,
        64,
        WriteFreezeBehavior::FallbackToS3,
    );
    wrong_perm.quota_engine.register_account(account_id);

    let err = wrong_perm
        .provider
        .put_object(PutObjectRequest::new(
            owner,
            "doc-wrong-perm",
            "v1",
            "text/markdown",
            payload.clone(),
        ))
        .await
        .expect_err("wrong permissionId must be rejected before writing anything");
    assert!(matches!(
        err,
        StorageError::OwnerMismatch {
            ref expected_permission_id,
            ref actual_permission_id,
        } if expected_permission_id == TEST_EXPECTED_PERMISSION_ID
            && actual_permission_id == TEST_INTRUDER_PERMISSION_ID
    ));
    assert_eq!(wrong_perm.drive_transport.folder_count(), 0);
    assert_eq!(wrong_perm.drive_transport.folder_create_calls(), 0);
    assert_eq!(wrong_perm.drive_transport.file_count(), 0);
    assert_eq!(wrong_perm.drive_transport.upload_init_calls(), 0);
    assert_eq!(wrong_perm.registry.object_count(), 0);
    assert!(wrong_perm.s3_backend.staging_keys().is_empty());

    // Case 3: Case-insensitive email match AND exact permissionId match succeeds.
    let valid_case = build_harness(
        "Owner@Drive-Test.Example",
        TEST_EXPECTED_PERMISSION_ID,
        64,
        WriteFreezeBehavior::FallbackToS3,
    );
    valid_case.quota_engine.register_account(account_id);
    let stored = valid_case
        .provider
        .put_object(PutObjectRequest::new(
            owner,
            "doc-valid-owner",
            "v1",
            "text/markdown",
            payload,
        ))
        .await
        .expect("matching case-insensitive email + permissionId must succeed");
    assert_eq!(stored.record.provider, StorageProviderKind::GoogleDrive);
    assert_eq!(valid_case.drive_transport.file_count(), 1);
}

#[tokio::test]
async fn t15_resumable_upload_recovers_after_disconnect_and_429_without_double_quota_charge() {
    let h = build_harness(
        TEST_EXPECTED_OWNER_EMAIL,
        TEST_EXPECTED_PERMISSION_ID,
        64,
        WriteFreezeBehavior::FallbackToS3,
    );
    let account_id = Uuid::now_v7();
    let owner = StorageOwner::account(account_id);
    h.quota_engine.register_account(account_id);

    // Payload spans multiple 64-byte chunks after 93-byte AES-256-GCM envelope framing.
    let payload: Vec<u8> = (0..512).map(|i| (i % 251) as u8).collect();
    let expected_plaintext_sha = sha256_hex(&payload);
    let upload_id = Uuid::now_v7();

    // Inject mid-transfer disconnect, HTTP 429 rate limit, and transient 503.
    h.drive_transport
        .enqueue_chunk_fault(InjectedDriveFault::DisconnectOnChunk);
    h.drive_transport
        .enqueue_chunk_fault(InjectedDriveFault::RateLimit429 {
            retry_after_secs: Some(3),
        });
    h.drive_transport
        .enqueue_chunk_fault(InjectedDriveFault::Transient503);

    let mut req = PutObjectRequest::new(
        owner,
        "doc-resumable",
        "v1",
        "application/octet-stream",
        payload.clone(),
    );
    req.upload_id = upload_id;

    let stored = h
        .provider
        .put_object(req)
        .await
        .expect("resumable upload must recover from disconnect, 429, and 503");

    let session = stored
        .resumable_session
        .as_ref()
        .expect("Drive uploads must return resumable session metadata");
    assert_eq!(session.upload_id, upload_id);
    assert_eq!(session.retry_count, 3);
    assert_eq!(h.drive_transport.upload_init_calls(), 1);
    assert_eq!(h.drive_transport.offset_query_calls(), 3);
    assert_eq!(h.drive_transport.file_count(), 1);

    let file_id = stored
        .record
        .external_file_id
        .as_deref()
        .expect("Drive fileId must be recorded");
    let raw_drive_bytes = h
        .drive_transport
        .raw_file_bytes(file_id)
        .expect("Drive file must exist");
    let expected_ciphertext_sha = sha256_hex(&raw_drive_bytes);

    assert_eq!(stored.record.plaintext_sha256, expected_plaintext_sha);
    assert_eq!(
        stored.record.ciphertext_sha256.as_deref(),
        Some(expected_ciphertext_sha.as_str())
    );
    assert_eq!(
        stored.ciphertext_size_bytes,
        (payload.len() + ENVELOPE_OVERHEAD_BYTES) as i64
    );

    // Exactly ONE quota charge (no double-charging across resumable retries).
    let summary = h
        .quota_engine
        .personal_summary(account_id)
        .expect("summary");
    assert_eq!(summary.used_bytes, payload.len() as i64);
    assert_eq!(summary.reserved_bytes, 0);
    h.quota_engine
        .verify_invariants()
        .expect("quota invariants must hold");

    // Temporary staging key under `_rox_tmp_staging/` must be cleaned up after commit.
    assert!(h.s3_backend.staging_keys().is_empty());

    // Readback decrypts and matches original bytes exactly.
    let read_back = h
        .provider
        .get_object(GetObjectRequest::new(owner, "doc-resumable", "v1"))
        .await
        .expect("readback must succeed");
    assert_eq!(read_back.bytes, payload);
    assert_eq!(read_back.plaintext_sha256, expected_plaintext_sha);

    // Corrupt ciphertext readback must fail with IntegrityMismatch and commit nothing.
    h.drive_transport
        .enqueue_chunk_fault(InjectedDriveFault::CorruptStoredCiphertext);
    let corrupt_err = h
        .provider
        .put_object(PutObjectRequest::new(
            owner,
            "doc-corrupt",
            "v1",
            "application/octet-stream",
            b"integrity-must-reject-corruption".to_vec(),
        ))
        .await
        .expect_err("corrupt ciphertext must be rejected");
    assert!(matches!(
        corrupt_err,
        StorageError::IntegrityMismatch {
            kind: DigestKind::Ciphertext,
            ..
        }
    ));
    assert!(
        h.registry
            .get("doc-corrupt", "v1")
            .await
            .expect("registry read")
            .is_none(),
        "corrupt upload must never commit a pointer into storage_object_providers"
    );
    assert_eq!(h.drive_transport.file_count(), 1);
    assert!(h.s3_backend.staging_keys().is_empty());
    let summary_after_corrupt = h
        .quota_engine
        .personal_summary(account_id)
        .expect("summary");
    assert_eq!(summary_after_corrupt.used_bytes, payload.len() as i64);
    assert_eq!(summary_after_corrupt.reserved_bytes, 0);

    // HTTP 401 AuthRevoked fails closed without retrying or charging quota.
    h.drive_transport
        .enqueue_chunk_fault(InjectedDriveFault::AuthRevoked401);
    let revoked_err = h
        .provider
        .put_object(PutObjectRequest::new(
            owner,
            "doc-revoked",
            "v1",
            "application/octet-stream",
            b"must-fail-closed-on-401".to_vec(),
        ))
        .await
        .expect_err("401 must fail closed");
    assert!(matches!(
        revoked_err,
        StorageError::Drive(DriveApiError {
            kind: DriveErrorKind::AuthRevoked,
            ..
        })
    ));
    assert_eq!(
        h.quota_engine
            .personal_summary(account_id)
            .expect("summary")
            .reserved_bytes,
        0
    );
    h.quota_engine
        .verify_invariants()
        .expect("quota invariants must hold after failures");
}

#[tokio::test]
async fn t15_two_users_and_one_team_folders_are_isolated_and_encrypted_with_distinct_keys() {
    let h = build_harness(
        TEST_EXPECTED_OWNER_EMAIL,
        TEST_EXPECTED_PERMISSION_ID,
        128,
        WriteFreezeBehavior::FallbackToS3,
    );

    let user_a_id = Uuid::now_v7();
    let user_b_id = Uuid::now_v7();
    let team_id = Uuid::now_v7();
    let user_a = StorageOwner::account(user_a_id);
    let user_b = StorageOwner::account(user_b_id);
    let team = StorageOwner::team(team_id);

    h.quota_engine.register_account(user_a_id);
    h.quota_engine.register_account(user_b_id);
    h.quota_engine.register_team(team_id);

    let shared_secret_plaintext =
        b"TOP-SECRET-ROX-PAYLOAD-SHOULD-NEVER-APPEAR-IN-GOOGLE-DRIVE".to_vec();

    let stored_a = h
        .provider
        .put_object(PutObjectRequest::new(
            user_a,
            "doc-a",
            "v1",
            "text/markdown",
            shared_secret_plaintext.clone(),
        ))
        .await
        .expect("user A upload");
    let stored_b = h
        .provider
        .put_object(PutObjectRequest::new(
            user_b,
            "doc-b",
            "v1",
            "text/markdown",
            shared_secret_plaintext.clone(),
        ))
        .await
        .expect("user B upload");
    let stored_team = h
        .provider
        .put_object(PutObjectRequest::new(
            team,
            "doc-team",
            "v1",
            "text/markdown",
            shared_secret_plaintext.clone(),
        ))
        .await
        .expect("team upload");

    // Verify deterministic folder paths without `macro|email` anywhere.
    let folder_a = stored_a
        .record
        .parent_folder_id
        .as_deref()
        .expect("folder A");
    let folder_b = stored_b
        .record
        .parent_folder_id
        .as_deref()
        .expect("folder B");
    let folder_t = stored_team
        .record
        .parent_folder_id
        .as_deref()
        .expect("folder team");
    let path_a = h.drive_transport.folder_path(folder_a).expect("path A");
    let path_b = h.drive_transport.folder_path(folder_b).expect("path B");
    let path_t = h.drive_transport.folder_path(folder_t).expect("path team");

    assert_eq!(path_a, format!("Rox/test/users/{user_a_id}"));
    assert_eq!(path_b, format!("Rox/test/users/{user_b_id}"));
    assert_eq!(path_t, format!("Rox/test/teams/{team_id}"));
    for folder_path in [&path_a, &path_b, &path_t] {
        assert!(!folder_path.contains("macro|"));
        assert!(!folder_path.contains('@'));
    }

    // Distinct owner KEKs and distinct ciphertexts even for identical plaintext.
    let key_a = stored_a.record.key_id.as_deref().expect("key A");
    let key_b = stored_b.record.key_id.as_deref().expect("key B");
    let key_t = stored_team.record.key_id.as_deref().expect("key team");
    assert_ne!(key_a, key_b);
    assert_ne!(key_a, key_t);
    assert_ne!(key_b, key_t);

    let file_a = stored_a.record.external_file_id.as_deref().expect("file A");
    let file_b = stored_b.record.external_file_id.as_deref().expect("file B");
    let file_t = stored_team
        .record
        .external_file_id
        .as_deref()
        .expect("file team");

    let raw_a = h.drive_transport.raw_file_bytes(file_a).expect("raw A");
    let raw_b = h.drive_transport.raw_file_bytes(file_b).expect("raw B");
    let raw_t = h.drive_transport.raw_file_bytes(file_t).expect("raw team");
    assert_ne!(raw_a, raw_b);
    assert_ne!(raw_a, raw_t);
    assert_ne!(raw_b, raw_t);

    // Raw ciphertext blobs on Drive must NEVER contain the plaintext payload.
    for raw in [&raw_a, &raw_b, &raw_t] {
        assert!(
            !raw.windows(shared_secret_plaintext.len())
                .any(|w| w == shared_secret_plaintext.as_slice()),
            "Drive blob must be envelope-encrypted and never contain plaintext"
        );
    }

    // Cross-owner reads are strictly forbidden both by object_id and by direct external_file_id.
    let drive = h.provider.drive_adapter().expect("drive adapter");
    assert!(matches!(
        h.provider
            .get_object(GetObjectRequest::new(user_b, "doc-a", "v1"))
            .await,
        Err(StorageError::Forbidden { .. })
    ));
    assert!(matches!(
        drive.download_by_external_file_id(user_b, file_a).await,
        Err(StorageError::Forbidden { .. })
    ));
    assert!(matches!(
        drive.download_by_external_file_id(user_a, file_t).await,
        Err(StorageError::Forbidden { .. })
    ));

    // Unmanaged file at Drive root and path traversal file IDs are rejected with PathEscapeForbidden.
    h.drive_transport
        .seed_unmanaged_root_file("root_unmanaged_file", b"unrelated-drive-file".to_vec());
    assert!(matches!(
        drive
            .download_by_external_file_id(user_a, "root_unmanaged_file")
            .await,
        Err(StorageError::PathEscapeForbidden { .. })
    ));
    assert!(matches!(
        drive
            .download_by_external_file_id(user_a, "../root_unmanaged_file")
            .await,
        Err(StorageError::PathEscapeForbidden { .. })
    ));
}

#[tokio::test]
async fn t16_markdown_docx_pdf_range_copy_trash_legacy_s3_and_write_freeze() {
    let h = build_harness(
        TEST_EXPECTED_OWNER_EMAIL,
        TEST_EXPECTED_PERMISSION_ID,
        128,
        WriteFreezeBehavior::FallbackToS3,
    );

    let user_a_id = Uuid::now_v7();
    let user_b_id = Uuid::now_v7();
    let user_a = StorageOwner::account(user_a_id);
    let user_b = StorageOwner::account(user_b_id);
    h.quota_engine.register_account(user_a_id);
    h.quota_engine.register_account(user_b_id);

    // 1. Markdown document sync snapshot on Google Drive.
    let markdown_bytes =
        b"# Rox Architecture\n\n- Switchable storage provider\n- Envelope AES-256-GCM\n".to_vec();
    let md_stored = h
        .provider
        .put_object(PutObjectRequest::new(
            user_a,
            "doc-md",
            "v1",
            "text/markdown",
            markdown_bytes.clone(),
        ))
        .await
        .expect("store markdown");
    assert_eq!(md_stored.record.provider, StorageProviderKind::GoogleDrive);
    let md_read = h
        .provider
        .get_object(GetObjectRequest::new(user_a, "doc-md", "v1"))
        .await
        .expect("read markdown");
    assert_eq!(md_read.bytes, markdown_bytes);
    assert_eq!(md_read.content_type, "text/markdown");

    // 2. DOCX source upload + simulated DOCX -> PDF conversion output on Google Drive.
    let docx_bytes =
        b"PK\x03\x04\x14\x00\x00\x00docx-source-payload-with-office-xml-parts".to_vec();
    let docx_mime = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
    let docx_stored = h
        .provider
        .put_object(PutObjectRequest::new(
            user_a,
            "doc-word",
            "v1",
            docx_mime,
            docx_bytes.clone(),
        ))
        .await
        .expect("store docx");
    assert_eq!(
        docx_stored.record.provider,
        StorageProviderKind::GoogleDrive
    );
    let docx_read = h
        .provider
        .get_object(GetObjectRequest::new(user_a, "doc-word", "v1"))
        .await
        .expect("read docx before conversion");
    assert_eq!(docx_read.bytes, docx_bytes);

    let pdf_bytes =
        b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n%%EOF\n".to_vec();
    let pdf_stored = h
        .provider
        .put_object(PutObjectRequest::new(
            user_a,
            "doc-word-pdf",
            "v1",
            "application/pdf",
            pdf_bytes.clone(),
        ))
        .await
        .expect("store converted pdf");
    assert_eq!(pdf_stored.record.provider, StorageProviderKind::GoogleDrive);

    // 3. HEAD + GET Range on encrypted Drive PDF.
    let pdf_head = h
        .provider
        .head_object(HeadObjectRequest {
            owner: user_a,
            object_id: "doc-word-pdf".to_owned(),
            version_id: "v1".to_owned(),
            legacy_s3_key: None,
        })
        .await
        .expect("head pdf");
    assert_eq!(pdf_head.provider, StorageProviderKind::GoogleDrive);
    assert_eq!(pdf_head.content_type, "application/pdf");
    assert_eq!(pdf_head.size_bytes, pdf_bytes.len() as i64);
    assert_eq!(
        pdf_head.ciphertext_size_bytes,
        (pdf_bytes.len() + ENVELOPE_OVERHEAD_BYTES) as i64
    );
    assert!(!pdf_head.trashed);

    let pdf_header_range = h
        .provider
        .get_range(GetRangeRequest {
            owner: user_a,
            object_id: "doc-word-pdf".to_owned(),
            version_id: "v1".to_owned(),
            start: 0,
            end_inclusive: 7,
            legacy_s3_key: None,
        })
        .await
        .expect("range read header");
    assert_eq!(pdf_header_range, b"%PDF-1.7");

    let pdf_tail_range = h
        .provider
        .get_range(GetRangeRequest {
            owner: user_a,
            object_id: "doc-word-pdf".to_owned(),
            version_id: "v1".to_owned(),
            start: (pdf_bytes.len() - 6) as u64,
            end_inclusive: 9_999,
            legacy_s3_key: None,
        })
        .await
        .expect("range read clamped tail");
    assert_eq!(pdf_tail_range, b"%%EOF\n");

    assert!(matches!(
        h.provider
            .get_range(GetRangeRequest {
                owner: user_a,
                object_id: "doc-word-pdf".to_owned(),
                version_id: "v1".to_owned(),
                start: 10,
                end_inclusive: 5,
                legacy_s3_key: None,
            })
            .await,
        Err(StorageError::InvalidRange { .. })
    ));

    // 4. Independent copy to recipient (`user_b`) charges recipient's quota and re-encrypts under user_b's key.
    let copy_meta = h
        .provider
        .copy_object(CopyObjectRequest {
            upload_id: Uuid::now_v7(),
            operation_id: Uuid::now_v7(),
            source_owner: user_a,
            source_object_id: "doc-word-pdf".to_owned(),
            source_version_id: "v1".to_owned(),
            source_legacy_s3_key: None,
            destination_owner: user_b,
            destination_object_id: "doc-word-pdf-copy".to_owned(),
            destination_version_id: "v1".to_owned(),
        })
        .await
        .expect("independent copy to user B");
    assert_ne!(copy_meta.record.key_id, pdf_stored.record.key_id);
    assert_ne!(
        copy_meta.record.external_file_id,
        pdf_stored.record.external_file_id
    );
    assert_eq!(
        h.quota_engine
            .personal_summary(user_b_id)
            .expect("user B summary")
            .used_bytes,
        pdf_bytes.len() as i64
    );

    // 5. Trash / Restore / Purge lifecycle: bytes stay occupied while trashed and free ONLY upon purge.
    let used_before_trash = h
        .quota_engine
        .personal_summary(user_a_id)
        .expect("user A summary")
        .used_bytes;
    let trashed = h
        .provider
        .trash_object(TrashObjectRequest {
            owner: user_a,
            object_id: "doc-word-pdf".to_owned(),
            version_id: "v1".to_owned(),
        })
        .await
        .expect("trash pdf");
    assert!(trashed.trashed);
    assert_eq!(
        h.quota_engine
            .personal_summary(user_a_id)
            .expect("user A summary")
            .used_bytes,
        used_before_trash,
        "trashing must NOT free logical quota bytes before purge"
    );
    assert!(matches!(
        h.provider
            .get_object(GetObjectRequest::new(user_a, "doc-word-pdf", "v1"))
            .await,
        Err(StorageError::Trashed { .. })
    ));
    let about_while_trashed = h.drive_transport.about().await.expect("about");
    assert!(
        about_while_trashed
            .storage_quota
            .usage_in_drive_trash
            .unwrap_or(0)
            > 0
    );

    // Restore makes object readable again without changing quota.
    let restored = h
        .provider
        .restore_object(RestoreObjectRequest {
            owner: user_a,
            object_id: "doc-word-pdf".to_owned(),
            version_id: "v1".to_owned(),
        })
        .await
        .expect("restore pdf");
    assert!(!restored.trashed);
    assert_eq!(
        h.provider
            .get_object(GetObjectRequest::new(user_a, "doc-word-pdf", "v1"))
            .await
            .expect("read restored pdf")
            .bytes,
        pdf_bytes
    );

    // Permanent purge deletes source from Drive, frees quota, and leaves user_b's copy intact!
    let purge_receipt = h
        .provider
        .purge_object(PurgeObjectRequest {
            owner: user_a,
            object_id: "doc-word-pdf".to_owned(),
            version_id: "v1".to_owned(),
        })
        .await
        .expect("purge pdf");
    assert_eq!(purge_receipt.freed_logical_bytes, pdf_bytes.len() as i64);
    assert_eq!(
        purge_receipt.freed_overhead_bytes,
        ENVELOPE_OVERHEAD_BYTES as i64
    );
    assert_eq!(
        h.quota_engine
            .personal_summary(user_a_id)
            .expect("user A summary after purge")
            .used_bytes,
        used_before_trash - pdf_bytes.len() as i64
    );
    assert_eq!(
        h.provider
            .get_object(GetObjectRequest::new(user_b, "doc-word-pdf-copy", "v1"))
            .await
            .expect("independent copy must survive source purge")
            .bytes,
        pdf_bytes
    );

    // 6. Legacy S3 link (absent from `storage_object_providers`) remains readable via S3 fallback.
    let legacy_key = "legacy/user-a/doc-legacy/v0.pdf";
    let legacy_bytes = b"%PDF-1.4\nlegacy-unregistered-s3-object-payload\n%%EOF\n".to_vec();
    h.s3_backend
        .put_object(legacy_key, "application/pdf", legacy_bytes.clone())
        .await
        .expect("seed legacy s3");

    let legacy_read = h
        .provider
        .get_object(
            GetObjectRequest::new(user_a, "doc-legacy", "v0").with_legacy_s3_key(legacy_key),
        )
        .await
        .expect("legacy s3 fallback read");
    assert!(legacy_read.legacy_fallback);
    assert_eq!(legacy_read.provider, StorageProviderKind::S3);
    assert_eq!(legacy_read.bytes, legacy_bytes);

    let legacy_range = h
        .provider
        .get_range(GetRangeRequest {
            owner: user_a,
            object_id: "doc-legacy".to_owned(),
            version_id: "v0".to_owned(),
            start: 0,
            end_inclusive: 7,
            legacy_s3_key: Some(legacy_key.to_owned()),
        })
        .await
        .expect("legacy s3 range read");
    assert_eq!(legacy_range, b"%PDF-1.4");

    // 7. Verified S3 -> Drive migration never deletes S3 source on verification failure,
    //    and switches pointer cleanly only after full SHA-256 verification.
    h.drive_transport
        .enqueue_chunk_fault(InjectedDriveFault::CorruptStoredCiphertext);
    let failed_migration = h
        .provider
        .migrate_object_s3_to_drive_verified(MigrateObjectRequest {
            upload_id: Uuid::now_v7(),
            operation_id: Uuid::now_v7(),
            owner: user_a,
            object_id: "doc-legacy".to_owned(),
            version_id: "v0".to_owned(),
            legacy_s3_key: Some(legacy_key.to_owned()),
            delete_source_after_verify: true,
            charge_quota_if_legacy: true,
        })
        .await
        .expect_err("corrupt migration must fail");
    assert!(matches!(
        failed_migration,
        StorageError::IntegrityMismatch { .. }
    ));
    assert!(
        h.s3_backend.contains_key(legacy_key),
        "original S3 object must NOT be deleted when Drive verification fails"
    );

    let migrated = h
        .provider
        .migrate_object_s3_to_drive_verified(MigrateObjectRequest {
            upload_id: Uuid::now_v7(),
            operation_id: Uuid::now_v7(),
            owner: user_a,
            object_id: "doc-legacy".to_owned(),
            version_id: "v0".to_owned(),
            legacy_s3_key: Some(legacy_key.to_owned()),
            delete_source_after_verify: true,
            charge_quota_if_legacy: true,
        })
        .await
        .expect("verified S3 -> Drive migration");
    assert_eq!(migrated.from_provider, StorageProviderKind::S3);
    assert_eq!(migrated.to_provider, StorageProviderKind::GoogleDrive);
    assert!(migrated.source_deleted);
    assert!(!h.s3_backend.contains_key(legacy_key));
    assert!(h.s3_backend.staging_keys().is_empty());

    let migrated_read = h
        .provider
        .get_object(GetObjectRequest::new(user_a, "doc-legacy", "v0"))
        .await
        .expect("read migrated object from Drive");
    assert_eq!(migrated_read.provider, StorageProviderKind::GoogleDrive);
    assert!(!migrated_read.legacy_fallback);
    assert_eq!(migrated_read.bytes, legacy_bytes);

    // 8. Drive write freeze (`drive_writes_enabled = false`):
    //    - Existing Drive objects remain 100% readable!
    //    - New writes route to S3 (FallbackToS3 mode).
    //    - New S3 -> Drive migrations are blocked (`DriveWritesDisabled`).
    h.provider.set_drive_writes_enabled(false);
    assert!(!h.provider.drive_writes_enabled());

    assert_eq!(
        h.provider
            .get_object(GetObjectRequest::new(user_a, "doc-legacy", "v0"))
            .await
            .expect("existing Drive object must stay readable during write freeze")
            .bytes,
        legacy_bytes
    );
    assert_eq!(
        h.provider
            .get_object(GetObjectRequest::new(user_a, "doc-md", "v1"))
            .await
            .expect("existing Drive markdown must stay readable during write freeze")
            .bytes,
        markdown_bytes
    );

    let post_freeze_write = h
        .provider
        .put_object(PutObjectRequest::new(
            user_a,
            "doc-after-freeze",
            "v1",
            "text/markdown",
            b"written-to-s3-while-drive-writes-frozen".to_vec(),
        ))
        .await
        .expect("new writes must fall back to S3 when Drive writes are frozen");
    assert_eq!(post_freeze_write.record.provider, StorageProviderKind::S3);

    assert!(matches!(
        h.provider
            .migrate_object_s3_to_drive_verified(MigrateObjectRequest {
                upload_id: Uuid::now_v7(),
                operation_id: Uuid::now_v7(),
                owner: user_a,
                object_id: "doc-after-freeze".to_owned(),
                version_id: "v1".to_owned(),
                legacy_s3_key: None,
                delete_source_after_verify: false,
                charge_quota_if_legacy: false,
            })
            .await,
        Err(StorageError::DriveWritesDisabled)
    ));

    // Bidirectional Drive -> S3 rollback works even while Drive writes are frozen!
    let rolled_back = h
        .provider
        .migrate_object_drive_to_s3_verified(MigrateObjectRequest {
            upload_id: Uuid::now_v7(),
            operation_id: Uuid::now_v7(),
            owner: user_a,
            object_id: "doc-md".to_owned(),
            version_id: "v1".to_owned(),
            legacy_s3_key: None,
            delete_source_after_verify: true,
            charge_quota_if_legacy: false,
        })
        .await
        .expect("Drive -> S3 verified rollback");
    assert_eq!(rolled_back.to_provider, StorageProviderKind::S3);
    assert!(rolled_back.source_deleted);
    assert_eq!(
        h.provider
            .get_object(GetObjectRequest::new(user_a, "doc-md", "v1"))
            .await
            .expect("read rolled-back markdown from S3")
            .bytes,
        markdown_bytes
    );

    // RejectDriveWrites mode explicitly blocks new Drive writes while preserving Drive reads.
    let strict_freeze = build_harness(
        TEST_EXPECTED_OWNER_EMAIL,
        TEST_EXPECTED_PERMISSION_ID,
        128,
        WriteFreezeBehavior::RejectDriveWrites,
    );
    strict_freeze.quota_engine.register_account(user_a_id);
    let _ = strict_freeze
        .provider
        .put_object(PutObjectRequest::new(
            user_a,
            "doc-before-strict-freeze",
            "v1",
            "text/markdown",
            b"readable-even-when-strict-freeze-active".to_vec(),
        ))
        .await
        .expect("initial Drive write");
    strict_freeze.provider.set_drive_writes_enabled(false);
    assert!(matches!(
        strict_freeze
            .provider
            .put_object(PutObjectRequest::new(
                user_a,
                "doc-blocked-strict-freeze",
                "v1",
                "text/markdown",
                b"must-be-rejected".to_vec(),
            ))
            .await,
        Err(StorageError::DriveWritesDisabled)
    ));
    assert_eq!(
        strict_freeze
            .provider
            .get_object(GetObjectRequest::new(
                user_a,
                "doc-before-strict-freeze",
                "v1",
            ))
            .await
            .expect("Drive read stays 100% functional under RejectDriveWrites")
            .bytes,
        b"readable-even-when-strict-freeze-active"
    );

    h.quota_engine
        .verify_invariants()
        .expect("all quota invariants must hold at end of T16");
}

#[tokio::test]
async fn t15_http_drive_transport_about_owner_and_error_classification_via_wiremock() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/drive/v3/about"))
        .and(header("authorization", "Bearer test-synthetic-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "user": {
                "emailAddress": TEST_EXPECTED_OWNER_EMAIL,
                "permissionId": TEST_EXPECTED_PERMISSION_ID
            },
            "storageQuota": {
                "limit": "1000000000000",
                "usage": "42000",
                "usageInDrive": "40000",
                "usageInDriveTrash": "2000"
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/drive/v3/files/file_401"))
        .respond_with(ResponseTemplate::new(401).set_body_string("unauthorized"))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/drive/v3/files/file_403_quota"))
        .respond_with(ResponseTemplate::new(403).set_body_json(serde_json::json!({
            "error": { "errors": [{ "reason": "storageQuotaExceeded" }] }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/drive/v3/files/file_403_perm"))
        .respond_with(ResponseTemplate::new(403).set_body_json(serde_json::json!({
            "error": { "errors": [{ "reason": "insufficientFilePermissions" }] }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/drive/v3/files/file_429"))
        .respond_with(
            ResponseTemplate::new(429)
                .insert_header("Retry-After", "7")
                .set_body_string("rate limited"),
        )
        .mount(&server)
        .await;

    let transport = HttpDriveTransport::with_endpoints(
        reqwest::Client::new(),
        format!("{}/drive/v3", server.uri()),
        format!("{}/upload/drive/v3", server.uri()),
        "test-synthetic-token",
    );

    let about = transport.about().await.expect("about.get via wiremock");
    assert_eq!(about.user.email_address, TEST_EXPECTED_OWNER_EMAIL);
    assert_eq!(about.user.permission_id, TEST_EXPECTED_PERMISSION_ID);
    assert_eq!(about.storage_quota.limit, Some(1_000_000_000_000));
    assert_eq!(about.storage_quota.usage, Some(42_000));
    assert_eq!(about.storage_quota.usage_in_drive, Some(40_000));
    assert_eq!(about.storage_quota.usage_in_drive_trash, Some(2_000));

    let err_401 = transport.download_file("file_401").await.expect_err("401");
    assert_eq!(err_401.kind, DriveErrorKind::AuthRevoked);
    assert!(!err_401.is_retryable());

    let err_quota = transport
        .download_file("file_403_quota")
        .await
        .expect_err("403 quota");
    assert_eq!(err_quota.kind, DriveErrorKind::QuotaExceeded);
    assert!(!err_quota.is_retryable());

    let err_perm = transport
        .download_file("file_403_perm")
        .await
        .expect_err("403 perm");
    assert_eq!(err_perm.kind, DriveErrorKind::PermissionDenied);
    assert!(!err_perm.is_retryable());

    let err_429 = transport.download_file("file_429").await.expect_err("429");
    assert_eq!(
        err_429.kind,
        DriveErrorKind::RateLimited {
            retry_after_secs: Some(7)
        }
    );
    assert!(err_429.is_retryable());
}

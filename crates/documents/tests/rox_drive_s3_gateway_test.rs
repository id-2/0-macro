#![cfg(all(feature = "outbound", feature = "axum"))]
//! Tests for the hardened S3-over-Google-Drive gateway (`rox-drive-s3-gateway`):
//! - Strict AWS SigV4 verification (header + presigned query TTL enforcement)
//! - Mandatory SHA-256 payload verification (`x-amz-checksum-sha256`, `x-amz-content-sha256`)
//! - Prohibition of unauthenticated/public reads (`PUBLIC_READ_BUCKETS` does not exist)
//! - Full S3 lifecycle (`PUT` -> `HEAD` -> `GET` -> `GET Range` -> overwrite -> `ListObjectsV2` -> `DELETE`)
//! - Live quota reporting via `GET /_rox/capacity` and fail-closed owner verification
//! - OAuth2 refresh-token auto-refresh in `ReqwestDriveClient` (`HttpDriveTransport`)
//! - Optional `#[ignore]` live Google Drive smoke test (`live_google_drive_s3_gateway_smoke`)

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use chrono::{DateTime, Duration, Utc};
use documents::outbound::storage_provider::{
    DriveCapacityReport, DriveOAuthRefreshConfig, DriveOwnerPolicy, DriveTransport, EnvelopeCipher,
    GatewayHealthResponse, GoogleDriveAdapter, HttpDriveTransport, InMemoryDriveTransport,
    InMemoryS3PointerIndex, InMemoryStorageObjectRegistry, MasterKey, OwnerKeyRing,
    PgS3PointerIndex, PgStorageObjectRegistry, ReqwestDriveClient, S3GatewayAuthConfig,
    S3GatewayConfig, S3GatewayState, S3PointerIndex, StorageObjectRegistry, UNSIGNED_PAYLOAD,
    presign_sigv4_url, s3_gateway_router, sha256_base64, sha256_hex, sign_sigv4_headers,
};
use http_body_util::BodyExt as _;
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt as _;
use user_quota::storage_quota::StorageOwner;
use uuid::Uuid;
use wiremock::matchers::{header as wm_header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const TEST_HOST: &str = "s3.rox-drive.local:9090";
const TEST_ACCESS_KEY: &str = "AKIA_ROX_DRIVE_TEST_KEY";
const TEST_SECRET_KEY: &str = "rox-drive-test-secret-access-key-0123456789";
const TEST_REGION: &str = "us-east-1";
const TEST_CAPACITY_BEARER: &str = "rox-admin-capacity-bearer-token";
const TEST_EXPECTED_OWNER_EMAIL: &str = "owner@drive-test.example";
const TEST_EXPECTED_PERMISSION_ID: &str = "perm-owner-s3gw-0001";
const TEST_INTRUDER_EMAIL: &str = "intruder@drive-test.example";
const TEST_INTRUDER_PERMISSION_ID: &str = "perm-intruder-9999";
const TEST_POOL_LIMIT_BYTES: i64 = 200_000_000_000;
const TEST_BASE_USAGE_BYTES: i64 = 5_000_000;

struct GatewayHarness {
    app: axum::Router,
    auth: S3GatewayAuthConfig,
    drive_transport: Arc<InMemoryDriveTransport>,
    pointers: Arc<InMemoryS3PointerIndex>,
}

fn build_gateway_harness(
    drive_owner_email: &str,
    drive_permission_id: &str,
    now: DateTime<Utc>,
) -> GatewayHarness {
    let drive_transport = Arc::new(InMemoryDriveTransport::new(
        drive_owner_email,
        drive_permission_id,
        Some(TEST_POOL_LIMIT_BYTES),
        TEST_BASE_USAGE_BYTES,
    ));
    let registry = Arc::new(InMemoryStorageObjectRegistry::new());
    let pointers = Arc::new(InMemoryS3PointerIndex::new());
    let cipher = EnvelopeCipher::new(Arc::new(OwnerKeyRing::new_ephemeral()));
    let policy = DriveOwnerPolicy::new(
        TEST_EXPECTED_OWNER_EMAIL,
        TEST_EXPECTED_PERMISSION_ID,
        "test",
    )
    .with_chunk_size(128);

    let drive_adapter = Arc::new(GoogleDriveAdapter::new(
        Arc::clone(&drive_transport) as Arc<dyn DriveTransport>,
        cipher,
        Arc::clone(&registry) as Arc<dyn StorageObjectRegistry>,
        policy,
    ));

    let auth = S3GatewayAuthConfig::new(TEST_ACCESS_KEY, TEST_SECRET_KEY, TEST_REGION)
        .with_capacity_bearer_token(TEST_CAPACITY_BEARER);
    let config = S3GatewayConfig::new(auth.clone());

    let state = Arc::new(
        S3GatewayState::new(
            drive_adapter,
            registry as Arc<dyn StorageObjectRegistry>,
            Arc::clone(&pointers) as Arc<dyn S3PointerIndex>,
            config,
        )
        .with_clock(move || now),
    );

    GatewayHarness {
        app: s3_gateway_router(state),
        auth,
        drive_transport,
        pointers,
    }
}

fn signed_request(
    method: Method,
    path_and_query: &str,
    extra_headers: &[(&str, &str)],
    body: Vec<u8>,
    auth: &S3GatewayAuthConfig,
    now: DateTime<Utc>,
) -> Request<Body> {
    let signed_headers = sign_sigv4_headers(
        &method,
        path_and_query,
        TEST_HOST,
        extra_headers,
        &body,
        auth,
        now,
    );
    let mut builder = Request::builder().method(method).uri(path_and_query);
    for (k, v) in signed_headers {
        builder = builder.header(k, v);
    }
    builder
        .body(Body::from(body))
        .expect("build signed http request")
}

async fn read_body_bytes(resp: axum::response::Response) -> Vec<u8> {
    resp.into_body()
        .collect()
        .await
        .expect("collect response body")
        .to_bytes()
        .to_vec()
}

#[tokio::test]
async fn expired_presigned_url_rejected_with_403_request_expired() {
    let now = Utc::now();
    let h = build_gateway_harness(TEST_EXPECTED_OWNER_EMAIL, TEST_EXPECTED_PERMISSION_ID, now);

    let payload = b"presigned-payload-ttl-enforcement".to_vec();
    let checksum_b64 = sha256_base64(&payload);

    // 1. Expired presigned PUT URL (signed 121s ago with 120s TTL) -> 403 RequestExpired.
    let expired_put_uri = presign_sigv4_url(
        &Method::PUT,
        "/rox-docs/expired/doc.txt",
        &[("x-amz-checksum-sha256", &checksum_b64)],
        TEST_HOST,
        &[],
        120,
        &h.auth,
        now - Duration::seconds(121),
    );
    let expired_put_req = Request::builder()
        .method(Method::PUT)
        .uri(&expired_put_uri)
        .header(header::HOST, TEST_HOST)
        .header(header::CONTENT_TYPE, "text/plain")
        .body(Body::from(payload.clone()))
        .expect("expired put req");
    let resp = h
        .app
        .clone()
        .oneshot(expired_put_req)
        .await
        .expect("router response");
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    let body_text = String::from_utf8(read_body_bytes(resp).await).expect("utf8 xml");
    assert!(
        body_text.contains("<Code>RequestExpired</Code>"),
        "expected RequestExpired XML, got: {body_text}"
    );
    assert_eq!(h.drive_transport.file_count(), 0);

    // 2. Fresh presigned PUT URL (signed 30s ago with 120s TTL) -> 200 OK.
    let valid_put_uri = presign_sigv4_url(
        &Method::PUT,
        "/rox-docs/valid/doc.txt",
        &[("x-amz-checksum-sha256", &checksum_b64)],
        TEST_HOST,
        &[],
        120,
        &h.auth,
        now - Duration::seconds(30),
    );
    let valid_put_req = Request::builder()
        .method(Method::PUT)
        .uri(&valid_put_uri)
        .header(header::HOST, TEST_HOST)
        .header(header::CONTENT_TYPE, "text/plain")
        .body(Body::from(payload.clone()))
        .expect("valid put req");
    let resp = h
        .app
        .clone()
        .oneshot(valid_put_req)
        .await
        .expect("router response");
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(h.drive_transport.file_count(), 1);

    // 3. Valid presigned GET succeeds; expired presigned GET is rejected with 403 RequestExpired.
    let valid_get_uri = presign_sigv4_url(
        &Method::GET,
        "/rox-docs/valid/doc.txt",
        &[],
        TEST_HOST,
        &[],
        60,
        &h.auth,
        now - Duration::seconds(10),
    );
    let resp = h
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(&valid_get_uri)
                .header(header::HOST, TEST_HOST)
                .body(Body::empty())
                .expect("valid get"),
        )
        .await
        .expect("router response");
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(read_body_bytes(resp).await, payload);

    let expired_get_uri = presign_sigv4_url(
        &Method::GET,
        "/rox-docs/valid/doc.txt",
        &[],
        TEST_HOST,
        &[],
        60,
        &h.auth,
        now - Duration::seconds(61),
    );
    let resp = h
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(&expired_get_uri)
                .header(header::HOST, TEST_HOST)
                .body(Body::empty())
                .expect("expired get"),
        )
        .await
        .expect("router response");
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    let body_text = String::from_utf8(read_body_bytes(resp).await).expect("utf8 xml");
    assert!(body_text.contains("<Code>RequestExpired</Code>"));
}

#[tokio::test]
async fn mismatched_checksum_sha256_and_content_sha256_rejected_with_400_bad_digest() {
    let now = Utc::now();
    let h = build_gateway_harness(TEST_EXPECTED_OWNER_EMAIL, TEST_EXPECTED_PERMISSION_ID, now);

    let original = b"authentic-rox-document-bytes".to_vec();
    let tampered = b"tampered-in-transit-bytes!!!".to_vec();
    let original_checksum_b64 = sha256_base64(&original);
    let original_content_hex = sha256_hex(&original);

    // Case 1: Header-signed PUT with wrong x-amz-checksum-sha256 -> 400 BadDigest.
    let bad_header_req = signed_request(
        Method::PUT,
        "/rox-docs/integrity/header.bin",
        &[
            ("content-type", "application/octet-stream"),
            ("x-amz-checksum-sha256", &original_checksum_b64),
        ],
        tampered.clone(),
        &h.auth,
        now,
    );
    let resp = h
        .app
        .clone()
        .oneshot(bad_header_req)
        .await
        .expect("router response");
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    let xml = String::from_utf8(read_body_bytes(resp).await).expect("utf8 xml");
    assert!(
        xml.contains("<Code>BadDigest</Code>"),
        "expected BadDigest XML, got: {xml}"
    );
    assert_eq!(h.drive_transport.file_count(), 0);

    // Case 2: Presigned PUT with tampered body against x-amz-checksum-sha256 query param -> 400 BadDigest.
    let presigned_uri = presign_sigv4_url(
        &Method::PUT,
        "/rox-docs/integrity/presigned.bin",
        &[("x-amz-checksum-sha256", &original_checksum_b64)],
        TEST_HOST,
        &[],
        120,
        &h.auth,
        now,
    );
    let bad_presigned_req = Request::builder()
        .method(Method::PUT)
        .uri(&presigned_uri)
        .header(header::HOST, TEST_HOST)
        .body(Body::from(tampered.clone()))
        .expect("presigned req");
    let resp = h
        .app
        .clone()
        .oneshot(bad_presigned_req)
        .await
        .expect("router response");
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    let xml = String::from_utf8(read_body_bytes(resp).await).expect("utf8 xml");
    assert!(xml.contains("<Code>BadDigest</Code>"));
    assert_eq!(h.drive_transport.file_count(), 0);

    // Case 3: Header-signed PUT where declared x-amz-content-sha256 does not match body -> 400 XAmzContentSHA256Mismatch.
    let bad_content_sha_req = signed_request(
        Method::PUT,
        "/rox-docs/integrity/content-sha.bin",
        &[("x-amz-content-sha256", &original_content_hex)],
        tampered,
        &h.auth,
        now,
    );
    let resp = h
        .app
        .clone()
        .oneshot(bad_content_sha_req)
        .await
        .expect("router response");
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    let xml = String::from_utf8(read_body_bytes(resp).await).expect("utf8 xml");
    assert!(
        xml.contains("<Code>XAmzContentSHA256Mismatch</Code>"),
        "expected XAmzContentSHA256Mismatch XML, got: {xml}"
    );
    assert_eq!(h.drive_transport.file_count(), 0);
}

#[tokio::test]
async fn unauthenticated_requests_rejected_with_403_no_public_read_buckets() {
    let now = Utc::now();
    let h = build_gateway_harness(TEST_EXPECTED_OWNER_EMAIL, TEST_EXPECTED_PERMISSION_ID, now);

    // Seed one object using valid SigV4 first.
    let put_req = signed_request(
        Method::PUT,
        "/public-named-bucket/secret.txt",
        &[("content-type", "text/plain")],
        b"never-publicly-readable".to_vec(),
        &h.auth,
        now,
    );
    let put_resp = h.app.clone().oneshot(put_req).await.expect("put resp");
    assert_eq!(put_resp.status(), StatusCode::OK);

    // Every S3 operation and /_rox/capacity MUST reject unauthenticated requests with 403 AccessDenied.
    let unauthed_cases = [
        (Method::GET, "/public-named-bucket/secret.txt"),
        (Method::HEAD, "/public-named-bucket/secret.txt"),
        (Method::PUT, "/public-named-bucket/new.txt"),
        (Method::DELETE, "/public-named-bucket/secret.txt"),
        (Method::GET, "/public-named-bucket?list-type=2"),
        (Method::GET, "/_rox/capacity"),
    ];
    for (method, uri) in unauthed_cases {
        let req = Request::builder()
            .method(method.clone())
            .uri(uri)
            .header(header::HOST, TEST_HOST)
            .body(Body::empty())
            .expect("unauthed req");
        let resp = h.app.clone().oneshot(req).await.expect("router resp");
        assert_eq!(
            resp.status(),
            StatusCode::FORBIDDEN,
            "unauthenticated {method} {uri} must return 403"
        );
        if method != Method::HEAD {
            let xml = String::from_utf8(read_body_bytes(resp).await).expect("utf8");
            assert!(xml.contains("<Code>AccessDenied</Code>"));
        }
    }

    // /healthz remains accessible without SigV4.
    let health_resp = h
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/healthz")
                .body(Body::empty())
                .expect("health req"),
        )
        .await
        .expect("health resp");
    assert_eq!(health_resp.status(), StatusCode::OK);
    let health: GatewayHealthResponse =
        serde_json::from_slice(&read_body_bytes(health_resp).await).expect("health json");
    assert_eq!(health.status, "ok");
    assert_eq!(health.provider, "rox-drive-s3-gateway");
}

#[tokio::test]
async fn full_sigv4_lifecycle_put_head_get_range_overwrite_list_delete() {
    let now = Utc::now();
    let h = build_gateway_harness(TEST_EXPECTED_OWNER_EMAIL, TEST_EXPECTED_PERMISSION_ID, now);

    let bucket = "rox-user-disk";
    let key = "docs/spec.pdf";
    let uri = format!("/{bucket}/{key}");

    let v1_bytes = b"%PDF-1.7\nROX-VERSION-ONE-SECRET-PAYLOAD-0123456789\n%%EOF\n".to_vec();
    let v1_checksum = sha256_base64(&v1_bytes);

    // 1. PUT v1 with SigV4 + x-amz-checksum-sha256.
    let put_v1 = signed_request(
        Method::PUT,
        &uri,
        &[
            ("content-type", "application/pdf"),
            ("x-amz-checksum-sha256", &v1_checksum),
        ],
        v1_bytes.clone(),
        &h.auth,
        now,
    );
    let resp = h.app.clone().oneshot(put_v1).await.expect("put v1");
    assert_eq!(resp.status(), StatusCode::OK);
    let v1_etag = resp
        .headers()
        .get(header::ETAG)
        .and_then(|v| v.to_str().ok())
        .expect("v1 etag")
        .to_owned();
    let v1_file_id = resp
        .headers()
        .get("x-rox-drive-file-id")
        .and_then(|v| v.to_str().ok())
        .expect("v1 file id")
        .to_owned();

    // Verify Google Drive holds encrypted ciphertext, NEVER plaintext!
    let raw_drive_blob = h
        .drive_transport
        .raw_file_bytes(&v1_file_id)
        .expect("raw drive file");
    assert!(
        !raw_drive_blob
            .windows(b"ROX-VERSION-ONE-SECRET-PAYLOAD".len())
            .any(|w| w == b"ROX-VERSION-ONE-SECRET-PAYLOAD"),
        "raw Drive blob must be envelope-encrypted"
    );

    // 2. HEAD returns Content-Length, ETag, Content-Type, Accept-Ranges: bytes.
    let head_resp = h
        .app
        .clone()
        .oneshot(signed_request(
            Method::HEAD,
            &uri,
            &[],
            Vec::new(),
            &h.auth,
            now,
        ))
        .await
        .expect("head v1");
    assert_eq!(head_resp.status(), StatusCode::OK);
    assert_eq!(
        head_resp.headers().get(header::CONTENT_LENGTH).unwrap(),
        &v1_bytes.len().to_string()
    );
    assert_eq!(head_resp.headers().get(header::ETAG).unwrap(), &v1_etag);
    assert_eq!(
        head_resp.headers().get(header::CONTENT_TYPE).unwrap(),
        "application/pdf"
    );
    assert_eq!(
        head_resp.headers().get(header::ACCEPT_RANGES).unwrap(),
        "bytes"
    );

    // 3. Full GET decrypts and returns exact v1 bytes.
    let get_resp = h
        .app
        .clone()
        .oneshot(signed_request(
            Method::GET,
            &uri,
            &[],
            Vec::new(),
            &h.auth,
            now,
        ))
        .await
        .expect("get v1");
    assert_eq!(get_resp.status(), StatusCode::OK);
    assert_eq!(read_body_bytes(get_resp).await, v1_bytes);

    // 4. GET Range (header, suffix, and invalid out-of-bounds).
    let range_resp = h
        .app
        .clone()
        .oneshot(signed_request(
            Method::GET,
            &uri,
            &[("range", "bytes=0-7")],
            Vec::new(),
            &h.auth,
            now,
        ))
        .await
        .expect("get range header");
    assert_eq!(range_resp.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        range_resp.headers().get(header::CONTENT_RANGE).unwrap(),
        &format!("bytes 0-7/{}", v1_bytes.len())
    );
    assert_eq!(read_body_bytes(range_resp).await, b"%PDF-1.7");

    let suffix_resp = h
        .app
        .clone()
        .oneshot(signed_request(
            Method::GET,
            &uri,
            &[("range", "bytes=-6")],
            Vec::new(),
            &h.auth,
            now,
        ))
        .await
        .expect("get range suffix");
    assert_eq!(suffix_resp.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(read_body_bytes(suffix_resp).await, b"%%EOF\n");

    let bad_range_resp = h
        .app
        .clone()
        .oneshot(signed_request(
            Method::GET,
            &uri,
            &[("range", "bytes=9999-10005")],
            Vec::new(),
            &h.auth,
            now,
        ))
        .await
        .expect("get invalid range");
    assert_eq!(bad_range_resp.status(), StatusCode::RANGE_NOT_SATISFIABLE);

    // 5. Overwrite SAME key with v2 payload -> proves bug #3 (Drive name collision) is fixed!
    let v2_bytes = b"%PDF-1.7\nROX-VERSION-TWO-UPDATED-CONTENT-LATEST\n%%EOF\n".to_vec();
    let v2_checksum = sha256_base64(&v2_bytes);
    let put_v2 = signed_request(
        Method::PUT,
        &uri,
        &[
            ("content-type", "application/pdf"),
            ("x-amz-checksum-sha256", &v2_checksum),
            ("x-amz-content-sha256", UNSIGNED_PAYLOAD),
        ],
        v2_bytes.clone(),
        &h.auth,
        now,
    );
    let resp_v2 = h.app.clone().oneshot(put_v2).await.expect("put v2");
    assert_eq!(resp_v2.status(), StatusCode::OK);
    let v2_etag = resp_v2
        .headers()
        .get(header::ETAG)
        .and_then(|v| v.to_str().ok())
        .expect("v2 etag")
        .to_owned();
    let v2_file_id = resp_v2
        .headers()
        .get("x-rox-drive-file-id")
        .and_then(|v| v.to_str().ok())
        .expect("v2 file id")
        .to_owned();
    assert_ne!(
        v1_file_id, v2_file_id,
        "overwrite must allocate a new immutable Drive fileId"
    );
    assert_ne!(v1_etag, v2_etag);
    assert_eq!(
        h.drive_transport.file_count(),
        1,
        "superseded Drive fileId must be cleaned up on overwrite"
    );

    let get_v2 = h
        .app
        .clone()
        .oneshot(signed_request(
            Method::GET,
            &uri,
            &[],
            Vec::new(),
            &h.auth,
            now,
        ))
        .await
        .expect("get v2");
    assert_eq!(get_v2.status(), StatusCode::OK);
    assert_eq!(read_body_bytes(get_v2).await, v2_bytes);

    // 6. Add sibling key + unrelated prefix key and verify ListObjectsV2 XML.
    for (extra_key, data) in [
        ("docs/notes.md", b"# Rox Notes".as_slice()),
        ("images/logo.png", b"\x89PNG\r\n\x1a\n".as_slice()),
    ] {
        let r = h
            .app
            .clone()
            .oneshot(signed_request(
                Method::PUT,
                &format!("/{bucket}/{extra_key}"),
                &[],
                data.to_vec(),
                &h.auth,
                now,
            ))
            .await
            .expect("put extra");
        assert_eq!(r.status(), StatusCode::OK);
    }

    let list_resp = h
        .app
        .clone()
        .oneshot(signed_request(
            Method::GET,
            &format!("/{bucket}?list-type=2&prefix=docs/"),
            &[],
            Vec::new(),
            &h.auth,
            now,
        ))
        .await
        .expect("list objects");
    assert_eq!(list_resp.status(), StatusCode::OK);
    let list_xml = String::from_utf8(read_body_bytes(list_resp).await).expect("list xml");
    assert!(list_xml.contains("<ListBucketResult"));
    assert!(list_xml.contains("<KeyCount>2</KeyCount>"));
    assert!(list_xml.contains("<Key>docs/notes.md</Key>"));
    assert!(list_xml.contains("<Key>docs/spec.pdf</Key>"));
    assert!(!list_xml.contains("images/logo.png"));

    // 7. DELETE removes pointer + Drive file; subsequent GET and HEAD return 404 NoSuchKey.
    let del_resp = h
        .app
        .clone()
        .oneshot(signed_request(
            Method::DELETE,
            &uri,
            &[],
            Vec::new(),
            &h.auth,
            now,
        ))
        .await
        .expect("delete");
    assert_eq!(del_resp.status(), StatusCode::NO_CONTENT);
    assert!(h.pointers.get(bucket, key).await.expect("ptr").is_none());

    let get_after_del = h
        .app
        .clone()
        .oneshot(signed_request(
            Method::GET,
            &uri,
            &[],
            Vec::new(),
            &h.auth,
            now,
        ))
        .await
        .expect("get after delete");
    assert_eq!(get_after_del.status(), StatusCode::NOT_FOUND);
    let err_xml = String::from_utf8(read_body_bytes(get_after_del).await).expect("404 xml");
    assert!(err_xml.contains("<Code>NoSuchKey</Code>"));
}

#[tokio::test]
async fn capacity_endpoint_returns_live_quota_and_rejects_wrong_owner() {
    let now = Utc::now();
    let h = build_gateway_harness(TEST_EXPECTED_OWNER_EMAIL, TEST_EXPECTED_PERMISSION_ID, now);

    // 1. GET /_rox/capacity via SigV4.
    let resp_sigv4 = h
        .app
        .clone()
        .oneshot(signed_request(
            Method::GET,
            "/_rox/capacity",
            &[],
            Vec::new(),
            &h.auth,
            now,
        ))
        .await
        .expect("capacity sigv4");
    assert_eq!(resp_sigv4.status(), StatusCode::OK);
    let body_raw = read_body_bytes(resp_sigv4).await;
    let body_text = String::from_utf8(body_raw.clone()).expect("utf8 json");
    assert!(
        !body_text.contains(TEST_EXPECTED_OWNER_EMAIL),
        "owner email must never be leaked in /_rox/capacity JSON"
    );
    let cap: DriveCapacityReport = serde_json::from_slice(&body_raw).expect("capacity json");
    assert_eq!(cap.total_bytes, Some(TEST_POOL_LIMIT_BYTES));
    assert_eq!(cap.used_bytes, TEST_BASE_USAGE_BYTES);
    assert_eq!(
        cap.free_bytes,
        Some(TEST_POOL_LIMIT_BYTES - TEST_BASE_USAGE_BYTES)
    );
    assert_eq!(cap.drive_usage_bytes, 0);
    assert_eq!(cap.trash_bytes, 0);
    assert_eq!(
        cap.verified_owner_permission_id,
        TEST_EXPECTED_PERMISSION_ID
    );
    assert!(cap.storage_capacity_verified);

    // 2. GET /_rox/capacity via admin Bearer token.
    let resp_bearer = h
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/_rox/capacity")
                .header(
                    header::AUTHORIZATION,
                    format!("Bearer {TEST_CAPACITY_BEARER}"),
                )
                .body(Body::empty())
                .expect("bearer req"),
        )
        .await
        .expect("capacity bearer");
    assert_eq!(resp_bearer.status(), StatusCode::OK);

    // 3. Wrong Drive owner email or permissionId fails closed with 403 and writes 0 files.
    for (bad_email, bad_perm) in [
        (TEST_INTRUDER_EMAIL, TEST_EXPECTED_PERMISSION_ID),
        (TEST_EXPECTED_OWNER_EMAIL, TEST_INTRUDER_PERMISSION_ID),
    ] {
        let bad_h = build_gateway_harness(bad_email, bad_perm, now);
        let cap_resp = bad_h
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/_rox/capacity")
                    .header(
                        header::AUTHORIZATION,
                        format!("Bearer {TEST_CAPACITY_BEARER}"),
                    )
                    .body(Body::empty())
                    .expect("bad owner capacity req"),
            )
            .await
            .expect("bad owner capacity resp");
        assert_eq!(cap_resp.status(), StatusCode::FORBIDDEN);
        let val: serde_json::Value =
            serde_json::from_slice(&read_body_bytes(cap_resp).await).expect("json");
        assert_eq!(val["storage_capacity_verified"], serde_json::json!(false));

        let put_resp = bad_h
            .app
            .clone()
            .oneshot(signed_request(
                Method::PUT,
                "/rox-docs/should-fail.txt",
                &[],
                b"must-not-write".to_vec(),
                &bad_h.auth,
                now,
            ))
            .await
            .expect("bad owner put resp");
        assert_eq!(put_resp.status(), StatusCode::FORBIDDEN);
        assert_eq!(bad_h.drive_transport.folder_count(), 0);
        assert_eq!(bad_h.drive_transport.file_count(), 0);
    }
}

#[tokio::test]
async fn reqwest_drive_client_auto_refreshes_oauth_token_on_401() {
    let mock_server = MockServer::start().await;

    // Initial request with stale access token receives 401.
    Mock::given(method("GET"))
        .and(path("/drive/v3/about"))
        .and(wm_header("authorization", "Bearer stale-token"))
        .respond_with(ResponseTemplate::new(401).set_body_json(serde_json::json!({
            "error": { "code": 401, "message": "Invalid Credentials" }
        })))
        .expect(1)
        .mount(&mock_server)
        .await;

    // OAuth token endpoint mints a fresh access token.
    Mock::given(method("POST"))
        .and(path("/oauth2/token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "access_token": "fresh-access-token",
            "expires_in": 3600,
            "token_type": "Bearer"
        })))
        .expect(1)
        .mount(&mock_server)
        .await;

    // Retry with refreshed token succeeds and returns storageQuota.
    Mock::given(method("GET"))
        .and(path("/drive/v3/about"))
        .and(wm_header("authorization", "Bearer fresh-access-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "user": {
                "emailAddress": TEST_EXPECTED_OWNER_EMAIL,
                "permissionId": TEST_EXPECTED_PERMISSION_ID
            },
            "storageQuota": {
                "limit": "1099511627776",
                "usage": "1048576",
                "usageInDrive": "1000000",
                "usageInDriveTrash": "48576"
            }
        })))
        .expect(1)
        .mount(&mock_server)
        .await;

    let refresh_cfg =
        DriveOAuthRefreshConfig::new("test-client-id", "test-client-secret", "test-refresh-token")
            .with_token_url(format!("{}/oauth2/token", mock_server.uri()));

    let client = ReqwestDriveClient::with_endpoints(
        reqwest::Client::new(),
        format!("{}/drive/v3", mock_server.uri()),
        format!("{}/upload/drive/v3", mock_server.uri()),
        "stale-token",
    )
    .with_oauth_refresh(refresh_cfg);

    let about = client
        .about()
        .await
        .expect("about.get must succeed after automatic OAuth refresh");
    assert_eq!(about.user.permission_id, TEST_EXPECTED_PERMISSION_ID);
    assert_eq!(about.storage_quota.limit, Some(1_099_511_627_776));
    assert_eq!(about.storage_quota.usage_in_drive, Some(1_000_000));
    assert_eq!(about.storage_quota.usage_in_drive_trash, Some(48_576));
}

fn build_pg_gateway_instance(
    pool: sqlx::PgPool,
    drive_transport: Arc<InMemoryDriveTransport>,
    key_ring: Arc<OwnerKeyRing>,
    auth: S3GatewayAuthConfig,
    now: DateTime<Utc>,
) -> (
    axum::Router,
    Arc<PgStorageObjectRegistry>,
    Arc<PgS3PointerIndex>,
) {
    let registry = Arc::new(PgStorageObjectRegistry::new(pool.clone()));
    let pointers = Arc::new(PgS3PointerIndex::new(pool));
    let cipher = EnvelopeCipher::new(key_ring);
    let policy = DriveOwnerPolicy::new(
        TEST_EXPECTED_OWNER_EMAIL,
        TEST_EXPECTED_PERMISSION_ID,
        "test",
    )
    .with_chunk_size(128);
    let drive_adapter = Arc::new(GoogleDriveAdapter::new(
        drive_transport as Arc<dyn DriveTransport>,
        cipher,
        Arc::clone(&registry) as Arc<dyn StorageObjectRegistry>,
        policy,
    ));
    let state = Arc::new(
        S3GatewayState::new(
            drive_adapter,
            Arc::clone(&registry) as Arc<dyn StorageObjectRegistry>,
            Arc::clone(&pointers) as Arc<dyn S3PointerIndex>,
            S3GatewayConfig::new(auth),
        )
        .with_clock(move || now),
    );
    (s3_gateway_router(state), registry, pointers)
}

#[tokio::test]
async fn pg_durable_indexes_survive_gateway_restart_and_multi_replica() {
    let Some(database_url) = macro_env_var::optional_read_env_var("DATABASE_URL")
        .ok()
        .flatten()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
    else {
        eprintln!(
            "skipping pg_durable_indexes_survive_gateway_restart_and_multi_replica: DATABASE_URL is unset"
        );
        return;
    };

    let bucket = "rox-durable";
    let key = "docs/report.pdf";
    let uri = format!("/{bucket}/{key}");
    let now = Utc::now();

    let auth = S3GatewayAuthConfig::new(TEST_ACCESS_KEY, TEST_SECRET_KEY, TEST_REGION)
        .with_capacity_bearer_token(TEST_CAPACITY_BEARER);
    let drive_transport = Arc::new(InMemoryDriveTransport::new(
        TEST_EXPECTED_OWNER_EMAIL,
        TEST_EXPECTED_PERMISSION_ID,
        Some(TEST_POOL_LIMIT_BYTES),
        TEST_BASE_USAGE_BYTES,
    ));
    let key_ring = Arc::new(OwnerKeyRing::new(MasterKey::from_bytes([0x42; 32])));

    // Connect pool A for Gateway instance A and clear any leftover rows from prior runs.
    let pool_a = PgPoolOptions::new()
        .max_connections(4)
        .connect(&database_url)
        .await
        .expect("connect pool A to DATABASE_URL");
    let (app_a, registry_a, pointers_a) = build_pg_gateway_instance(
        pool_a.clone(),
        Arc::clone(&drive_transport),
        Arc::clone(&key_ring),
        auth.clone(),
        now,
    );
    for stale in pointers_a
        .list_prefix(bucket, "")
        .await
        .expect("list stale pointers")
    {
        let _ = pointers_a.delete(&stale.bucket, &stale.key).await;
        let _ = registry_a.delete(&stale.object_id, &stale.version_id).await;
    }

    // 1. Gateway instance A executes PUT /rox-durable/docs/report.pdf (+ sibling keys for ListObjectsV2).
    let v1_bytes = b"%PDF-1.7\nROX-DURABLE-REPORT-V1-PAYLOAD-0123456789\n%%EOF\n".to_vec();
    let v1_checksum = sha256_base64(&v1_bytes);
    let put_v1 = signed_request(
        Method::PUT,
        &uri,
        &[
            ("content-type", "application/pdf"),
            ("x-amz-checksum-sha256", &v1_checksum),
        ],
        v1_bytes.clone(),
        &auth,
        now,
    );
    let resp_v1 = app_a.clone().oneshot(put_v1).await.expect("put v1 on A");
    assert_eq!(resp_v1.status(), StatusCode::OK);
    let v1_etag = resp_v1
        .headers()
        .get(header::ETAG)
        .and_then(|v| v.to_str().ok())
        .expect("v1 etag")
        .to_owned();
    let v1_file_id = resp_v1
        .headers()
        .get("x-rox-drive-file-id")
        .and_then(|v| v.to_str().ok())
        .expect("v1 file id")
        .to_owned();
    let v1_version_id = resp_v1
        .headers()
        .get("x-rox-version-id")
        .and_then(|v| v.to_str().ok())
        .expect("v1 version id")
        .to_owned();

    let v1_ptr_from_a = pointers_a
        .get(bucket, key)
        .await
        .expect("get v1 pointer on A")
        .expect("v1 pointer persisted in PG");
    let v1_object_id = v1_ptr_from_a.object_id.clone();

    for (extra_key, data) in [
        ("docs/summary.txt", b"summary-v1".as_slice()),
        ("other/skip.txt", b"outside-prefix".as_slice()),
    ] {
        let extra_resp = app_a
            .clone()
            .oneshot(signed_request(
                Method::PUT,
                &format!("/{bucket}/{extra_key}"),
                &[("content-type", "text/plain")],
                data.to_vec(),
                &auth,
                now,
            ))
            .await
            .expect("put sibling key on A");
        assert_eq!(extra_resp.status(), StatusCode::OK);
    }
    assert_eq!(drive_transport.file_count(), 3);

    // Drop Gateway instance A completely to simulate full process restart / separate replica.
    drop(app_a);
    drop(registry_a);
    drop(pointers_a);
    pool_a.close().await;

    // 2. Construct brand-new Gateway instance B sharing ONLY PostgreSQL + mock Drive store.
    let pool_b = PgPoolOptions::new()
        .max_connections(4)
        .connect(&database_url)
        .await
        .expect("connect pool B to DATABASE_URL");
    let (app_b, registry_b, pointers_b) = build_pg_gateway_instance(
        pool_b.clone(),
        Arc::clone(&drive_transport),
        Arc::clone(&key_ring),
        auth.clone(),
        now,
    );

    // 3. HEAD on Gateway B returns persisted metadata.
    let head_resp = app_b
        .clone()
        .oneshot(signed_request(
            Method::HEAD,
            &uri,
            &[],
            Vec::new(),
            &auth,
            now,
        ))
        .await
        .expect("head on B");
    assert_eq!(head_resp.status(), StatusCode::OK);
    assert_eq!(
        head_resp.headers().get(header::CONTENT_LENGTH).unwrap(),
        &v1_bytes.len().to_string()
    );
    assert_eq!(head_resp.headers().get(header::ETAG).unwrap(), &v1_etag);
    assert_eq!(
        head_resp.headers().get(header::CONTENT_TYPE).unwrap(),
        "application/pdf"
    );
    assert_eq!(
        head_resp.headers().get(header::ACCEPT_RANGES).unwrap(),
        "bytes"
    );

    // 4. Full GET on Gateway B decrypts and returns exact v1 bytes.
    let get_resp = app_b
        .clone()
        .oneshot(signed_request(
            Method::GET,
            &uri,
            &[],
            Vec::new(),
            &auth,
            now,
        ))
        .await
        .expect("get on B");
    assert_eq!(get_resp.status(), StatusCode::OK);
    assert_eq!(read_body_bytes(get_resp).await, v1_bytes);

    // 5. GET Range on Gateway B serves 206 Partial Content.
    let range_resp = app_b
        .clone()
        .oneshot(signed_request(
            Method::GET,
            &uri,
            &[("range", "bytes=0-7")],
            Vec::new(),
            &auth,
            now,
        ))
        .await
        .expect("get range on B");
    assert_eq!(range_resp.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        range_resp.headers().get(header::CONTENT_RANGE).unwrap(),
        &format!("bytes 0-7/{}", v1_bytes.len())
    );
    assert_eq!(read_body_bytes(range_resp).await, b"%PDF-1.7");

    // 6. ListObjectsV2 on Gateway B returns persisted keys in lexicographical order under prefix.
    let list_resp = app_b
        .clone()
        .oneshot(signed_request(
            Method::GET,
            &format!("/{bucket}?list-type=2&prefix=docs/"),
            &[],
            Vec::new(),
            &auth,
            now,
        ))
        .await
        .expect("list objects on B");
    assert_eq!(list_resp.status(), StatusCode::OK);
    let list_xml = String::from_utf8(read_body_bytes(list_resp).await).expect("list xml");
    assert!(list_xml.contains("<KeyCount>2</KeyCount>"));
    let pos_report = list_xml
        .find("<Key>docs/report.pdf</Key>")
        .expect("report.pdf listed");
    let pos_summary = list_xml
        .find("<Key>docs/summary.txt</Key>")
        .expect("summary.txt listed");
    assert!(
        pos_report < pos_summary,
        "ListObjectsV2 must order keys lexicographically"
    );
    assert!(!list_xml.contains("other/skip.txt"));

    // 7. Overwrite on Gateway B updates PostgreSQL pointer + cleans up superseded Drive fileId & registry row.
    let v2_bytes = b"%PDF-1.7\nROX-DURABLE-REPORT-V2-OVERWRITTEN-ON-B\n%%EOF\n".to_vec();
    let v2_checksum = sha256_base64(&v2_bytes);
    let put_v2 = signed_request(
        Method::PUT,
        &uri,
        &[
            ("content-type", "application/pdf"),
            ("x-amz-checksum-sha256", &v2_checksum),
        ],
        v2_bytes.clone(),
        &auth,
        now,
    );
    let resp_v2 = app_b
        .clone()
        .oneshot(put_v2)
        .await
        .expect("overwrite v2 on B");
    assert_eq!(resp_v2.status(), StatusCode::OK);
    let v2_etag = resp_v2
        .headers()
        .get(header::ETAG)
        .and_then(|v| v.to_str().ok())
        .expect("v2 etag")
        .to_owned();
    let v2_file_id = resp_v2
        .headers()
        .get("x-rox-drive-file-id")
        .and_then(|v| v.to_str().ok())
        .expect("v2 file id")
        .to_owned();
    assert_ne!(v1_file_id, v2_file_id);
    assert_ne!(v1_etag, v2_etag);
    assert!(
        drive_transport.raw_file_bytes(&v1_file_id).is_none(),
        "superseded Drive fileId must be deleted on overwrite"
    );
    assert_eq!(drive_transport.file_count(), 3);
    assert!(
        registry_b
            .get(&v1_object_id, &v1_version_id)
            .await
            .expect("check old registry row")
            .is_none(),
        "superseded storage_object_providers row must be removed on overwrite"
    );

    let get_v2_resp = app_b
        .clone()
        .oneshot(signed_request(
            Method::GET,
            &uri,
            &[],
            Vec::new(),
            &auth,
            now,
        ))
        .await
        .expect("get v2 on B");
    assert_eq!(get_v2_resp.status(), StatusCode::OK);
    assert_eq!(read_body_bytes(get_v2_resp).await, v2_bytes);

    // 8. DELETE on Gateway B removes pointer, registry row, and Drive file; subsequent GET/HEAD return 404.
    let del_resp = app_b
        .clone()
        .oneshot(signed_request(
            Method::DELETE,
            &uri,
            &[],
            Vec::new(),
            &auth,
            now,
        ))
        .await
        .expect("delete on B");
    assert_eq!(del_resp.status(), StatusCode::NO_CONTENT);
    assert!(
        pointers_b
            .get(bucket, key)
            .await
            .expect("get pointer after delete")
            .is_none()
    );
    assert!(drive_transport.raw_file_bytes(&v2_file_id).is_none());

    let get_after_del = app_b
        .clone()
        .oneshot(signed_request(
            Method::GET,
            &uri,
            &[],
            Vec::new(),
            &auth,
            now,
        ))
        .await
        .expect("get after delete on B");
    assert_eq!(get_after_del.status(), StatusCode::NOT_FOUND);
    let err_xml = String::from_utf8(read_body_bytes(get_after_del).await).expect("404 xml");
    assert!(err_xml.contains("<Code>NoSuchKey</Code>"));

    // Clean up remaining sibling objects so the database and mock Drive store finish empty.
    for extra_key in ["docs/summary.txt", "other/skip.txt"] {
        let r = app_b
            .clone()
            .oneshot(signed_request(
                Method::DELETE,
                &format!("/{bucket}/{extra_key}"),
                &[],
                Vec::new(),
                &auth,
                now,
            ))
            .await
            .expect("cleanup sibling delete");
        assert_eq!(r.status(), StatusCode::NO_CONTENT);
    }
    assert_eq!(drive_transport.file_count(), 0);
    assert!(
        pointers_b
            .list_prefix(bucket, "")
            .await
            .expect("verify bucket empty")
            .is_empty()
    );
    pool_b.close().await;
}

#[tokio::test]
#[ignore = "requires live Google Drive OAuth token in ROX_DRIVE_LIVE_ACCESS_TOKEN, ROX_DRIVE_EXPECTED_OWNER, ROX_DRIVE_EXPECTED_OWNER_PERMISSION_ID"]
async fn live_google_drive_s3_gateway_smoke() {
    let token = macro_env_var::read_env_var("ROX_DRIVE_LIVE_ACCESS_TOKEN")
        .expect("ROX_DRIVE_LIVE_ACCESS_TOKEN must be set");
    let expected_owner = macro_env_var::read_env_var("ROX_DRIVE_EXPECTED_OWNER")
        .expect("ROX_DRIVE_EXPECTED_OWNER must be set");
    let expected_perm_id = macro_env_var::read_env_var("ROX_DRIVE_EXPECTED_OWNER_PERMISSION_ID")
        .expect("ROX_DRIVE_EXPECTED_OWNER_PERMISSION_ID must be set");

    let transport = Arc::new(HttpDriveTransport::new(token));
    let registry = Arc::new(InMemoryStorageObjectRegistry::new());
    let pointers = Arc::new(InMemoryS3PointerIndex::new());
    let cipher = EnvelopeCipher::new(Arc::new(OwnerKeyRing::new_ephemeral()));
    let smoke_owner = StorageOwner::account(Uuid::now_v7());

    // Uses `Rox/smoke-test/users/<uuid>` for isolated live verification.
    let policy = DriveOwnerPolicy::new(expected_owner, expected_perm_id.clone(), "smoke-test");
    let drive_adapter = Arc::new(GoogleDriveAdapter::new(
        Arc::clone(&transport) as Arc<dyn DriveTransport>,
        cipher,
        Arc::clone(&registry) as Arc<dyn StorageObjectRegistry>,
        policy,
    ));

    let auth = S3GatewayAuthConfig::new(TEST_ACCESS_KEY, TEST_SECRET_KEY, TEST_REGION)
        .with_capacity_bearer_token(TEST_CAPACITY_BEARER);
    let config = S3GatewayConfig::new(auth.clone()).with_default_owner(smoke_owner);
    let state = Arc::new(S3GatewayState::new(
        Arc::clone(&drive_adapter),
        registry as Arc<dyn StorageObjectRegistry>,
        pointers as Arc<dyn S3PointerIndex>,
        config,
    ));
    let app = s3_gateway_router(state);

    // 1. Verify GET /_rox/capacity against real Google Drive about.get.
    let now = Utc::now();
    let cap_resp = app
        .clone()
        .oneshot(signed_request(
            Method::GET,
            "/_rox/capacity",
            &[],
            Vec::new(),
            &auth,
            now,
        ))
        .await
        .expect("live capacity");
    assert_eq!(cap_resp.status(), StatusCode::OK);
    let cap: DriveCapacityReport =
        serde_json::from_slice(&read_body_bytes(cap_resp).await).expect("capacity json");
    assert!(cap.storage_capacity_verified);
    assert_eq!(cap.verified_owner_permission_id, expected_perm_id);

    // 2. PUT isolated encrypted object under Rox/smoke-test/, verify GET + SHA-256 + Range.
    let smoke_key = format!("smoke-test/object-{}.bin", Uuid::now_v7());
    let uri = format!("/rox-smoke/{smoke_key}");
    let payload = b"ROX-LIVE-DRIVE-S3-GATEWAY-SMOKE-TEST-PAYLOAD-0123456789".to_vec();
    let checksum = sha256_base64(&payload);

    let put_resp = app
        .clone()
        .oneshot(signed_request(
            Method::PUT,
            &uri,
            &[
                ("content-type", "application/octet-stream"),
                ("x-amz-checksum-sha256", &checksum),
            ],
            payload.clone(),
            &auth,
            Utc::now(),
        ))
        .await
        .expect("live put");
    assert_eq!(put_resp.status(), StatusCode::OK);

    let get_resp = app
        .clone()
        .oneshot(signed_request(
            Method::GET,
            &uri,
            &[],
            Vec::new(),
            &auth,
            Utc::now(),
        ))
        .await
        .expect("live get");
    assert_eq!(get_resp.status(), StatusCode::OK);
    let got_bytes = read_body_bytes(get_resp).await;
    assert_eq!(got_bytes, payload);
    assert_eq!(sha256_hex(&got_bytes), sha256_hex(&payload));

    let range_resp = app
        .clone()
        .oneshot(signed_request(
            Method::GET,
            &uri,
            &[("range", "bytes=0-15")],
            Vec::new(),
            &auth,
            Utc::now(),
        ))
        .await
        .expect("live range");
    assert_eq!(range_resp.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(read_body_bytes(range_resp).await, &payload[0..=15]);

    // 3. Purge the test object and clean up the temporary `Rox/smoke-test` folder cleanly.
    let del_resp = app
        .clone()
        .oneshot(signed_request(
            Method::DELETE,
            &uri,
            &[],
            Vec::new(),
            &auth,
            Utc::now(),
        ))
        .await
        .expect("live delete");
    assert_eq!(del_resp.status(), StatusCode::NO_CONTENT);

    if let Ok(Some(rox_folder)) = transport.find_folder(None, "Rox").await
        && let Ok(Some(smoke_folder)) = transport
            .find_folder(Some(&rox_folder.id), "smoke-test")
            .await
    {
        let _ = transport.delete_file(&smoke_folder.id).await;
    }
}

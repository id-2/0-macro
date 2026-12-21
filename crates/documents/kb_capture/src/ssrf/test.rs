use super::*;

#[test]
fn allows_standard_public_https_and_http_urls() {
    for valid in [
        "https://example.com/articles/rust-architecture#intro",
        "http://8.8.8.8/feed.xml",
        "https://arxiv.org/abs/2401.12345",
        "https://[2606:4700:4700::1111]/status",
    ] {
        let parsed = validate_public_capture_url(valid).unwrap();
        assert!(parsed.fragment().is_none(), "{valid} should strip fragment");
    }
}

#[test]
fn rejects_non_http_schemes_and_embedded_credentials() {
    for bad_scheme in [
        "file:///etc/passwd",
        "ftp://example.com/archive.tar",
        "javascript:alert(1)",
        "data:text/html,<h1>hi</h1>",
        "gopher://example.com/1",
    ] {
        assert!(
            matches!(
                validate_public_capture_url(bad_scheme),
                Err(KbCaptureError::InvalidScheme(_))
            ),
            "{bad_scheme} must be rejected"
        );
    }

    assert!(matches!(
        validate_public_capture_url("https://admin:secret@example.com/private"),
        Err(KbCaptureError::InvalidUrl(_))
    ));
}

#[test]
fn rejects_private_loopback_metadata_cgnat_and_wrapped_ipv6_ssrf_targets() {
    for blocked in [
        "http://localhost:3000/internal",
        "http://api.localhost/v1/keys",
        "http://printer.local/status",
        "http://metadata.google.internal/computeMetadata/v1/",
        "http://127.0.0.1:8080/admin",
        "http://127.255.255.254/",
        "http://0.0.0.0/",
        "http://10.0.0.5/secret",
        "http://172.16.0.1/secret",
        "http://172.31.255.254/secret",
        "http://192.168.1.1/router",
        "http://169.254.169.254/latest/meta-data/",
        "http://100.64.0.10/tailscale",
        "http://[::1]:8000/",
        "http://[fc00::1]/",
        "http://[fd00:ec2::254]/latest/meta-data/",
        "http://[fe80::1]/",
        "http://[::ffff:127.0.0.1]/",
        "http://[::ffff:169.254.169.254]/",
        "http://[64:ff9b::7f00:1]/",
        "http://[2002:7f00:1::]/",
    ] {
        assert!(
            matches!(
                validate_public_capture_url(blocked),
                Err(KbCaptureError::BlockedEndpoint(_))
            ),
            "{blocked} must be blocked as an SSRF target"
        );
    }
}

#[tokio::test]
async fn safe_client_refuses_loopback_before_opening_socket() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let client = SafeCaptureHttpClient::new().unwrap();

    let result = client.get_text(&format!("http://{addr}/secret")).await;
    assert!(matches!(result, Err(KbCaptureError::BlockedEndpoint(_))));
}

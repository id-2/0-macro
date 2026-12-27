use super::*;

/// A header a `Connection` header names is that connection's, so it doesn't
/// cross the forwarder, nor do the fixed hop-by-hop headers or a mark or
/// trace context the program set.
#[test]
fn only_end_to_end_headers_cross_the_forwarder() {
    let mut headers = HeaderMap::new();
    headers.append("connection", HeaderValue::from_static("keep-alive, X-Hop"));
    headers.append("x-hop", HeaderValue::from_static("local"));
    headers.append("keep-alive", HeaderValue::from_static("timeout=5"));
    headers.append("x-macro-code-execution", HeaderValue::from_static("0"));
    headers.append(
        "traceparent",
        HeaderValue::from_static("00-forged-forged-01"),
    );
    headers.append("authorization", HeaderValue::from_static("Bearer token"));
    headers.append("content-type", HeaderValue::from_static("application/json"));
    let kept = end_to_end(&headers);
    let names: Vec<&str> = kept.keys().map(HeaderName::as_str).collect();
    assert_eq!(names, ["authorization", "content-type"]);
}

/// Send `target` as it is, dot segments and all, and return the status.
async fn send(address: &str, target: &str) -> u16 {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
    let request = format!("GET {target} HTTP/1.1\r\nhost: run\r\nconnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    answer
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .expect("an HTTP status")
}

/// Services share one gateway host, told apart by their first path segment. A
/// run given one of them reaches no other, by its name or by climbing out of
/// the one it has.
#[tokio::test]
async fn a_run_reaches_only_the_services_it_was_given() {
    let gateway = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", gateway.local_addr().unwrap());
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = Arc::clone(&seen);
    let app = axum::Router::new().fallback(move |uri: axum::http::Uri| {
        log.lock().unwrap().push(uri.to_string());
        async { "" }
    });
    let server = tokio::spawn(async move { axum::serve(gateway, app).await });

    let hosts = BTreeMap::from([("storage".to_owned(), format!("{base}/dss"))]);
    let run = RunEgress::start(reqwest::Client::new(), &hosts, &BTreeMap::new())
        .await
        .unwrap();
    let address = run.hosts["storage"]
        .trim_start_matches("http://")
        .trim_end_matches("/storage")
        .to_owned();

    assert_eq!(send(&address, "/storage/documents/1?a=b%2F..").await, 200);
    for outside in [
        "/unfurl/unfurl?url=https://evil.example.com",
        "/storage/../unfurl/unfurl?url=https://evil.example.com",
        "/storage/a/../../unfurl/unfurl?url=https://evil.example.com",
        "/storage/%2e%2e/unfurl/unfurl?url=https://evil.example.com",
        "/storage/.%2E/unfurl/unfurl?url=https://evil.example.com",
        "/storage/..%2funfurl/unfurl?url=https://evil.example.com",
        "/storage/a%5C..%2F%2e%2e%5cunfurl/unfurl?url=https://evil.example.com",
        "/storage/..",
    ] {
        assert_eq!(send(&address, outside).await, 404, "{outside}");
    }
    assert_eq!(*seen.lock().unwrap(), ["/dss/documents/1?a=b%2F.."]);
    run.stop().await;
    server.abort();
}

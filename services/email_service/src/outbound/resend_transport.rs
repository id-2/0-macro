//! Outbound HTTP transport for Resend (`POST /emails`) used by first-party `@rox.one` sends.

use std::collections::BTreeMap;
use std::time::Duration;

use base64::Engine as _;
use email_api_client_core::models::{EmailApiError, RateLimitOrigin, SendRejectionReason};
use email_core::scheduled_delivery::SubmissionError;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zeroize::Zeroizing;

/// Resend HTTP API client for `@rox.one` outbound email delivery.
#[derive(Clone)]
pub struct ResendMailTransport {
    http: reqwest::Client,
    api_key: Option<Zeroizing<String>>,
    base_url: String,
}

/// Outbound email payload sent to Resend's `POST /emails` endpoint.
#[derive(Debug, Clone, Serialize)]
pub struct ResendEmailPayload {
    pub from: String,
    pub to: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cc: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bcc: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<String>,
    pub subject: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub html: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub headers: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<ResendAttachment>,
}

/// Attachment entry encoded in base64 for Resend's `POST /emails` endpoint.
#[derive(Debug, Clone, Serialize)]
pub struct ResendAttachment {
    pub filename: String,
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_id: Option<String>,
}

impl ResendAttachment {
    /// Encodes raw attachment bytes into a Resend API attachment payload.
    pub fn from_bytes(
        filename: impl Into<String>,
        content_type: impl Into<String>,
        content_id: Option<String>,
        bytes: &[u8],
    ) -> Self {
        let mime = content_type.into();
        Self {
            filename: filename.into(),
            content: base64::engine::general_purpose::STANDARD.encode(bytes),
            content_type: (!mime.trim().is_empty()).then_some(mime),
            content_id: content_id
                .map(|cid| cid.trim().trim_matches(['<', '>']).to_owned())
                .filter(|cid| !cid.is_empty()),
        }
    }
}

#[derive(Debug, Deserialize)]
struct ResendSuccessResponse {
    id: String,
}

#[derive(Debug, Deserialize)]
struct ResendErrorResponse {
    name: Option<String>,
}

impl ResendMailTransport {
    /// Creates a Resend transport targeting `base_url` (for example `https://api.resend.com`).
    pub fn new(api_key: Option<String>, base_url: impl Into<String>) -> Self {
        let api_key = api_key
            .map(|k| k.trim().to_owned())
            .filter(|k| !k.is_empty())
            .map(Zeroizing::new);
        let base_url = base_url.into().trim().trim_end_matches('/').to_owned();
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            http,
            api_key,
            base_url,
        }
    }

    /// Returns whether `RESEND_API_KEY` is configured.
    pub fn is_configured(&self) -> bool {
        self.api_key.is_some()
    }

    /// Submits one email to `POST {base_url}/emails` with idempotency key `rox-send-{message_db_id}`.
    #[tracing::instrument(skip(self, payload), fields(%message_db_id))]
    pub async fn send(
        &self,
        message_db_id: Uuid,
        payload: &ResendEmailPayload,
    ) -> Result<String, SubmissionError> {
        self.send_with_idempotency_key(&format!("rox-send-{message_db_id}"), payload)
            .await
    }

    /// Submits one email to `POST {base_url}/emails` with an explicit idempotency key.
    #[tracing::instrument(skip(self, payload), fields(%idempotency_key))]
    pub async fn send_with_idempotency_key(
        &self,
        idempotency_key: &str,
        payload: &ResendEmailPayload,
    ) -> Result<String, SubmissionError> {
        let Some(api_key) = self.api_key.as_deref() else {
            return Err(SubmissionError::Rejected(
                EmailApiError::Permanent {
                    message: "RESEND_API_KEY is not configured".to_owned(),
                }
                .into(),
            ));
        };

        let url = format!("{}/emails", self.base_url);
        let response = self
            .http
            .post(&url)
            .bearer_auth(api_key.as_str())
            .header("Idempotency-Key", idempotency_key)
            .json(payload)
            .send()
            .await
            .map_err(|error| {
                SubmissionError::Uncertain(
                    EmailApiError::Transient {
                        message: format!("Resend HTTP request failed: {}", error.without_url()),
                    }
                    .into(),
                )
            })?;

        let status = response.status();
        let retry_after = parse_retry_after(response.headers());
        if status.is_success() {
            let parsed = response
                .json::<ResendSuccessResponse>()
                .await
                .map_err(|error| {
                    SubmissionError::Uncertain(
                        EmailApiError::Transient {
                            message: format!("Resend success response malformed: {error}"),
                        }
                        .into(),
                    )
                })?;
            if parsed.id.trim().is_empty() {
                return Err(SubmissionError::Uncertain(
                    EmailApiError::Transient {
                        message: "Resend returned an empty message id".to_owned(),
                    }
                    .into(),
                ));
            }
            return Ok(parsed.id);
        }

        let error_code = response
            .json::<ResendErrorResponse>()
            .await
            .ok()
            .and_then(|err| err.name)
            .map(|name| name.trim().chars().take(64).collect::<String>())
            .filter(|name| {
                !name.is_empty()
                    && name
                        .chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
            });

        match status.as_u16() {
            401 => Err(SubmissionError::Rejected(
                EmailApiError::AuthRequired.into(),
            )),
            403 => Err(SubmissionError::Rejected(EmailApiError::Forbidden.into())),
            400 | 422 => Err(SubmissionError::Rejected(
                EmailApiError::SendRejected {
                    reason: SendRejectionReason::ProviderRejected,
                    refusal: None,
                    message: match error_code {
                        Some(code) => format!("Resend rejected outbound email ({status}: {code})"),
                        None => format!("Resend rejected outbound email ({status})"),
                    },
                }
                .into(),
            )),
            429 => Err(SubmissionError::Rejected(
                EmailApiError::RateLimited {
                    retry_after,
                    origin: RateLimitOrigin::Provider { concurrency: false },
                }
                .into(),
            )),
            _ => Err(SubmissionError::Uncertain(
                EmailApiError::Transient {
                    message: format!("Resend server failure ({status})"),
                }
                .into(),
            )),
        }
    }
}

fn parse_retry_after(headers: &reqwest::header::HeaderMap) -> Option<Duration> {
    headers
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u64>().ok())
        .map(Duration::from_secs)
}

#[cfg(test)]
mod test {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    async fn spawn_mock_resend(
        status_line: &'static str,
        extra_headers: &'static str,
        body: &'static str,
    ) -> (
        String,
        tokio::sync::oneshot::Receiver<String>,
        tokio::task::JoinHandle<()>,
    ) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (tx, rx) = tokio::sync::oneshot::channel();
        let handle = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 8192];
            let mut total = 0usize;
            let mut content_len = 0usize;
            let mut header_end = None;
            loop {
                let n = socket.read(&mut buf[total..]).await.unwrap();
                if n == 0 {
                    break;
                }
                total += n;
                if header_end.is_none()
                    && let Some(pos) = buf[..total].windows(4).position(|w| w == b"\r\n\r\n")
                {
                    header_end = Some(pos + 4);
                    let headers_str = String::from_utf8_lossy(&buf[..pos]);
                    for line in headers_str.lines() {
                        if let Some((k, v)) = line.split_once(':')
                            && k.trim().eq_ignore_ascii_case("content-length")
                        {
                            content_len = v.trim().parse::<usize>().unwrap_or(0);
                        }
                    }
                }
                if let Some(end) = header_end
                    && total >= end + content_len
                {
                    break;
                }
            }
            let _ = tx.send(String::from_utf8_lossy(&buf[..total]).into_owned());
            let response = format!(
                "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}{extra_headers}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(response.as_bytes()).await.unwrap();
        });
        (format!("http://{addr}"), rx, handle)
    }

    fn sample_payload() -> ResendEmailPayload {
        let mut headers = BTreeMap::new();
        headers.insert("Message-ID".to_owned(), "<msg-1@rox.one>".to_owned());
        ResendEmailPayload {
            from: "Ada <ada@rox.one>".to_owned(),
            to: vec!["bob@example.com".to_owned()],
            cc: vec![],
            bcc: vec![],
            reply_to: Some("reply@rox.one".to_owned()),
            subject: "Hello".to_owned(),
            html: Some("<p>Hi</p>".to_owned()),
            text: Some("Hi".to_owned()),
            headers,
            attachments: vec![ResendAttachment::from_bytes(
                "note.txt",
                "text/plain",
                None,
                b"hello",
            )],
        }
    }

    #[tokio::test]
    async fn resend_transport_sends_expected_http_request_and_maps_200() {
        let (base_url, req_rx, server) =
            spawn_mock_resend("200 OK", "", r#"{"id":"re_12345"}"#).await;
        let transport = ResendMailTransport::new(Some("re_secret".to_owned()), base_url);
        let msg_id = Uuid::now_v7();

        let id = transport.send(msg_id, &sample_payload()).await.unwrap();
        assert_eq!(id, "re_12345");

        let raw_req = req_rx.await.unwrap();
        let lower = raw_req.to_ascii_lowercase();
        assert!(raw_req.starts_with("POST /emails HTTP/1.1\r\n"));
        assert!(lower.contains("authorization: bearer re_secret\r\n"));
        assert!(lower.contains(&format!("idempotency-key: rox-send-{msg_id}\r\n")));
        assert!(raw_req.contains(r#""from":"Ada <ada@rox.one>""#));
        assert!(raw_req.contains(r#""reply_to":"reply@rox.one""#));
        assert!(raw_req.contains(r#""Message-ID":"<msg-1@rox.one>""#));
        assert!(raw_req.contains(r#""content":"aGVsbG8=""#));
        server.await.unwrap();
    }

    #[tokio::test]
    async fn resend_transport_maps_error_statuses() {
        let msg_id = Uuid::now_v7();
        let payload = sample_payload();

        let missing_key = ResendMailTransport::new(None, "http://127.0.0.1:1");
        assert!(matches!(
            missing_key.send(msg_id, &payload).await,
            Err(SubmissionError::Rejected(_))
        ));

        let (base_401, _, s401) =
            spawn_mock_resend("401 Unauthorized", "", r#"{"name":"invalid_api_key"}"#).await;
        let err = ResendMailTransport::new(Some("k".into()), base_401)
            .send(msg_id, &payload)
            .await
            .unwrap_err();
        assert!(matches!(
            err,
            SubmissionError::Rejected(e) if matches!(e.downcast_ref::<EmailApiError>(), Some(EmailApiError::AuthRequired))
        ));
        s401.await.unwrap();

        let (base_403, _, s403) =
            spawn_mock_resend("403 Forbidden", "", r#"{"message":"forbidden"}"#).await;
        let err = ResendMailTransport::new(Some("k".into()), base_403)
            .send(msg_id, &payload)
            .await
            .unwrap_err();
        assert!(matches!(
            err,
            SubmissionError::Rejected(e) if matches!(e.downcast_ref::<EmailApiError>(), Some(EmailApiError::Forbidden))
        ));
        s403.await.unwrap();

        let (base_422, _, s422) =
            spawn_mock_resend("422 Unprocessable Entity", "", r#"{"message":"bad"}"#).await;
        let err = ResendMailTransport::new(Some("k".into()), base_422)
            .send(msg_id, &payload)
            .await
            .unwrap_err();
        assert!(matches!(
            err,
            SubmissionError::Rejected(e) if matches!(e.downcast_ref::<EmailApiError>(), Some(EmailApiError::SendRejected { .. }))
        ));
        s422.await.unwrap();

        let (base_429, _, s429) = spawn_mock_resend(
            "429 Too Many Requests",
            "\r\nRetry-After: 7",
            r#"{"message":"slow down"}"#,
        )
        .await;
        let err = ResendMailTransport::new(Some("k".into()), base_429)
            .send(msg_id, &payload)
            .await
            .unwrap_err();
        assert!(matches!(
            err,
            SubmissionError::Rejected(e) if matches!(
                e.downcast_ref::<EmailApiError>(),
                Some(EmailApiError::RateLimited { retry_after: Some(d), .. }) if *d == Duration::from_secs(7)
            )
        ));
        s429.await.unwrap();

        let (base_500, _, s500) =
            spawn_mock_resend("500 Internal Server Error", "", r#"{"message":"oops"}"#).await;
        let err = ResendMailTransport::new(Some("k".into()), base_500)
            .send(msg_id, &payload)
            .await
            .unwrap_err();
        assert!(matches!(err, SubmissionError::Uncertain(_)));
        s500.await.unwrap();
    }
}

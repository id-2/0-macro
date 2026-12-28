//! What the messengers' HTTP adapters share. Several APIs carry the token in
//! the URL, so no error, log or span here keeps one.

use egress_guard::{is_blocked_host, is_blocked_ip};
use messenger_bot_core::bot::{BotError, BotResult};
use reqwest::{
    Certificate, Client, ClientBuilder, RequestBuilder, Response,
    dns::{Addrs, Name, Resolve, Resolving},
};
use std::{net::SocketAddr, sync::Arc, time::Duration};
use url::Url;

#[cfg(test)]
mod test;

/// Longest wait for an ordinary answer.
const TIMEOUT: Duration = Duration::from_secs(30);
/// Longest wait for an upload or a download.
pub(crate) const TRANSFER_TIMEOUT: Duration = Duration::from_secs(120);
/// Largest JSON answer read.
const ANSWER_LIMIT: usize = 8 * 1024 * 1024;

/// The client of one adapter, for a messenger at a fixed address.
pub fn client() -> Result<Client, reqwest::Error> {
    builder().build()
}

fn builder() -> ClientBuilder {
    Client::builder()
        .timeout(TIMEOUT)
        .connect_timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
}

/// Authorities to trust, from their PEM; `None` when it holds none.
pub fn certificates(pem: &str) -> Option<Vec<Certificate>> {
    Certificate::from_pem_bundle(pem.as_bytes())
        .ok()
        .filter(|found| !found.is_empty())
}

/// Requests to addresses someone else chose: a server its customers name, or
/// a file link in an answer. Only public hosts, only over HTTPS.
#[derive(Clone)]
pub struct PublicWeb {
    client: Client,
    /// Tests answer from this machine.
    #[cfg(test)]
    local: bool,
}

impl PublicWeb {
    /// `authorities` are trusted beside the usual ones, for a messenger whose
    /// certificates another one signs.
    pub fn new(authorities: Vec<Certificate>) -> Result<Self, reqwest::Error> {
        let builder = builder().dns_resolver(Arc::new(PublicOnly));
        let client = authorities
            .into_iter()
            .fold(builder, ClientBuilder::add_root_certificate)
            .build()?;
        Ok(Self {
            client,
            #[cfg(test)]
            local: false,
        })
    }

    #[cfg(test)]
    pub(crate) fn local() -> Self {
        Self {
            client: client().unwrap(),
            local: true,
        }
    }

    pub(crate) fn client(&self) -> &Client {
        &self.client
    }

    /// Accept `url` when it can only lead to a public host.
    pub(crate) fn check(&self, url: &str) -> BotResult<Url> {
        let url = Url::parse(url).map_err(|_| BotError::Invalid(NOT_PUBLIC))?;
        #[cfg(test)]
        if self.local {
            return Ok(url);
        }
        let public = url.scheme() == "https"
            && url.username().is_empty()
            && url.password().is_none()
            && url.host_str().is_some_and(|host| !is_blocked_host(host));
        if public {
            Ok(url)
        } else {
            Err(BotError::Invalid(NOT_PUBLIC).into())
        }
    }

    /// Download the file behind a link of at most `limit` bytes.
    pub(crate) async fn download(&self, url: &str, limit: usize) -> BotResult<Vec<u8>> {
        let url = self.check(url)?;
        file(self.client.get(url), limit).await
    }
}

const NOT_PUBLIC: &str = "the address must be a public https:// address";

/// Resolves names to public addresses only, at the moment of connecting.
struct PublicOnly;

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let public: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0u16))
                .await?
                .filter(|address| !is_blocked_ip(address.ip()))
                .collect();
            if public.is_empty() {
                return Err("the host has no public address".into());
            }
            Ok(Box::new(public.into_iter()) as Addrs)
        })
    }
}

/// Request a file of at most `limit` bytes.
pub(crate) async fn file(request: RequestBuilder, limit: usize) -> BotResult<Vec<u8>> {
    file_body(send(request.timeout(TRANSFER_TIMEOUT)).await?, limit).await
}

/// Read the file a request answered with.
pub(crate) async fn file_body(response: Response, limit: usize) -> BotResult<Vec<u8>> {
    match response.status().as_u16() {
        200 => read(response, limit).await?.ok_or_else(|| {
            BotError::Rejected {
                code: "file_too_large",
            }
            .into()
        }),
        429 | 500.. => Err(BotError::Unclear.into()),
        _ => Err(BotError::Rejected {
            code: "file_unavailable",
        }
        .into()),
    }
}

/// A failed request without its URL. Only a failure to connect proves that
/// the messenger did not see it.
fn unanswered(error: reqwest::Error) -> rootcause::Report<BotError> {
    let context = if error.is_connect() {
        BotError::Unreachable
    } else {
        BotError::Unclear
    };
    rootcause::Report::new(error.without_url()).context(context)
}

/// For steps before the one that posts: without an answer it is still certain
/// that nothing was posted.
pub(crate) fn nothing_posted(error: rootcause::Report<BotError>) -> rootcause::Report<BotError> {
    if *error.current_context() == BotError::Unclear {
        error.context(BotError::Unreachable)
    } else {
        error
    }
}

/// Send a request in the current trace.
pub(crate) async fn send(request: RequestBuilder) -> BotResult<Response> {
    let mut headers = reqwest::header::HeaderMap::new();
    rox_tower_layers::inject_trace_headers(&mut headers);
    request.headers(headers).send().await.map_err(unanswered)
}

/// Read a body of at most `limit` bytes; `None` when it is longer.
pub(crate) async fn read(mut response: Response, limit: usize) -> BotResult<Option<Vec<u8>>> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(unanswered)? {
        if body.len() + chunk.len() > limit {
            return Ok(None);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(Some(body))
}

/// Read a JSON answer. One that is not the documented shape leaves open
/// whether the messenger acted; the answer itself is not reported.
pub(crate) async fn json<T: serde::de::DeserializeOwned>(response: Response) -> BotResult<T> {
    let body = read(response, ANSWER_LIMIT)
        .await?
        .ok_or(BotError::Unclear)?;
    serde_json::from_slice(&body).map_err(|error| {
        rootcause::report!(
            "unexpected answer: {:?} at line {} column {}",
            error.classify(),
            error.line(),
            error.column()
        )
        .context(BotError::Unclear)
    })
}

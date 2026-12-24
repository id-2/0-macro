//! Reading a login out of a browser and putting one into the next.
//!
//! Nothing here is logged, and errors never say what was in a login.

use super::cdp::{CdpError, Connection};
use super::page::Page;
use crate::agent_browser::access::login_of_site;
use crate::agent_browser::port::{LoginCookie, LoginState, OriginStorage, PackageError};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::Duration;

/// The most a site's storage may hold to be kept, in characters.
const MAX_STORAGE_CHARS: usize = 256 * 1024;

/// The most origins whose storage is put in place.
const MAX_ORIGINS: usize = 10;

/// How long putting the storage of one origin in place may take.
const RESTORE_LIMIT: Duration = Duration::from_secs(4);

/// A cookie as Chrome tells it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BrowserCookie {
    name: String,
    value: String,
    domain: String,
    path: String,
    /// Seconds since 1970; below zero for one that ends with the browser.
    #[serde(default)]
    expires: f64,
    #[serde(default)]
    session: bool,
    #[serde(default)]
    http_only: bool,
    #[serde(default)]
    secure: bool,
    same_site: Option<String>,
}

impl From<BrowserCookie> for LoginCookie {
    fn from(cookie: BrowserCookie) -> Self {
        let lasts = !cookie.session && cookie.expires > 0.0;
        Self {
            name: cookie.name,
            value: cookie.value,
            domain: cookie.domain,
            path: cookie.path,
            // Fractions of a second don't matter, and the cast saturates.
            expires_at_secs: lasts.then_some(cookie.expires as u64),
            http_only: cookie.http_only,
            secure: cookie.secure,
            same_site: cookie.same_site,
        }
    }
}

/// The cookie as Chrome takes it.
fn cookie_param(cookie: &LoginCookie) -> Value {
    let mut param = json!({
        "name": cookie.name,
        "value": cookie.value,
        "path": cookie.path,
        "httpOnly": cookie.http_only,
        "secure": cookie.secure,
    });
    if cookie.domain.starts_with('.') {
        param["domain"] = json!(cookie.domain);
    } else {
        // Named by its domain, a cookie of one host would be sent to all under
        // it, and one called `__Host-` would be refused.
        let scheme = if cookie.secure { "https" } else { "http" };
        param["url"] = json!(format!("{scheme}://{}{}", cookie.domain, cookie.path));
    }
    if let Some(expires) = cookie.expires_at_secs {
        param["expires"] = json!(expires);
    }
    if let Some(same_site) = &cookie.same_site {
        param["sameSite"] = json!(same_site);
    }
    param
}

#[derive(Deserialize)]
struct ExportedStorage {
    origin: String,
    items: BTreeMap<String, String>,
}

/// The login for `site` and what is under it, and no other site's.
pub(super) async fn export(
    connection: &Connection,
    page: &Page,
    site: &str,
) -> Result<LoginState, PackageError> {
    let mut answer = connection
        .send(Some(&page.session), "Network.getAllCookies", json!({}))
        .await
        .map_err(super::page::failure)?;
    let cookies: Vec<BrowserCookie> =
        serde_json::from_value(answer["cookies"].take()).map_err(|_| unreadable())?;

    // A login without its storage is still worth keeping.
    let storage = page
        .ask(
            connection,
            json!({ "op": "exportStorage", "max": MAX_STORAGE_CHARS }),
        )
        .await
        .ok()
        .filter(|answer| answer["ok"] == true)
        .and_then(|answer| serde_json::from_value::<ExportedStorage>(answer).ok())
        .map(|storage| OriginStorage {
            origin: storage.origin,
            items: storage.items,
        });
    let everything = LoginState {
        cookies: cookies.into_iter().map(LoginCookie::from).collect(),
        storage: storage.into_iter().collect(),
    };
    Ok(login_of_site(everything, site))
}

fn unreadable() -> PackageError {
    PackageError::new("invalid_login", "the browser's login could not be read")
}

/// Put `logins` in place before the first page loads. What can't be is left
/// out: the site then asks to sign in.
pub(super) async fn restore(
    connection: &Connection,
    page: &Page,
    logins: &[LoginState],
) -> Result<(), PackageError> {
    let cookies: Vec<Value> = logins
        .iter()
        .flat_map(|login| &login.cookies)
        .map(cookie_param)
        .collect();
    if !cookies.is_empty() {
        let all = set_cookies(connection, page, &cookies).await;
        if all == Err(CdpError::Refused) {
            // One bad cookie refuses them all.
            for cookie in &cookies {
                match set_cookies(connection, page, std::slice::from_ref(cookie)).await {
                    Ok(()) | Err(CdpError::Refused) => {}
                    Err(error) => return Err(super::page::failure(error)),
                }
            }
        } else {
            all.map_err(super::page::failure)?;
        }
    }

    let origins: Vec<&OriginStorage> = logins
        .iter()
        .flat_map(|login| &login.storage)
        .filter(|origin| !origin.items.is_empty())
        .take(MAX_ORIGINS)
        .collect();
    if origins.is_empty() {
        return Ok(());
    }
    // Storage can be written only by a page of its origin, so each origin gets
    // an empty page that is answered here and never asked of the site.
    let intercept = json!({ "patterns": [{ "urlPattern": "*" }] });
    connection
        .send(Some(&page.session), "Fetch.enable", intercept)
        .await
        .map_err(super::page::failure)?;
    for origin in origins {
        let restored = restore_origin(connection, page, origin);
        let restored = tokio::time::timeout(RESTORE_LIMIT, restored).await;
        if !matches!(restored, Ok(Ok(()))) {
            tracing::warn!("a saved login's storage was not put in place");
        }
    }
    // Left on, it would hold back every page.
    connection
        .send(Some(&page.session), "Fetch.disable", json!({}))
        .await
        .map(drop)
        .map_err(super::page::failure)
}

async fn set_cookies(
    connection: &Connection,
    page: &Page,
    cookies: &[Value],
) -> Result<(), CdpError> {
    connection
        .send(
            Some(&page.session),
            "Network.setCookies",
            json!({ "cookies": cookies }),
        )
        .await
        .map(drop)
}

async fn restore_origin(
    connection: &Connection,
    page: &Page,
    storage: &OriginStorage,
) -> Result<(), PackageError> {
    let mut requests = connection.paused_requests();
    let answer_with_nothing = async {
        loop {
            let Ok(request) = requests.recv().await else {
                return;
            };
            if request.page_session != page.session {
                continue;
            }
            let response = json!({
                "requestId": request.request_id,
                "responseCode": 200,
                "responseHeaders": [{ "name": "content-type", "value": "text/html" }],
                "body": STANDARD.encode("<!doctype html><title></title>"),
            });
            // A request that is gone needs no answer.
            let _ = connection
                .send(Some(&page.session), "Fetch.fulfillRequest", response)
                .await;
        }
    };
    let write = async {
        let address = json!({ "url": format!("{}/", storage.origin) });
        connection
            .send(Some(&page.session), "Page.navigate", address)
            .await
            .map_err(super::page::failure)?;
        let written = page
            .ask(
                connection,
                json!({
                    "op": "restoreStorage",
                    "origin": storage.origin,
                    "items": storage.items,
                }),
            )
            .await?;
        if written["ok"] == true {
            Ok(())
        } else {
            Err(unreadable())
        }
    };
    tokio::select! {
        written = write => written,
        () = answer_with_nothing => Err(super::page::failure(CdpError::Lost)),
    }
}

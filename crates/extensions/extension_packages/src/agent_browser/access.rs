//! Where a session may go, decided by whoever opens it.
//!
//! The extension's own sessions go by its "allowed hosts" setting
//! ([`ListedHosts`]). A personal bot's go by the list its owner keeps with the
//! bot, so the extension's setting never reaches them.

use super::port::{LoginState, PackageError};
use std::future::Future;

/// The code of a page on Rox itself. A browser that got there is closed.
pub const ROX_HOST: &str = "rox_host_not_allowed";

/// The code of a page where the owner has to watch, and does not.
pub const OWNER_AWAY: &str = "owner_away";

/// The code of a session whose sites or logins were taken away. Its browser is
/// closed.
pub const ACCESS_CHANGED: &str = "access_changed";

/// What a new session is opened with.
#[derive(Debug, Default)]
pub struct SessionAccess {
    /// Host names, and `*.` before a name for what is under it.
    pub allowed_hosts: Vec<String>,
    /// Names this state of the access; [`Visit::revision`] later.
    pub revision: i64,
    /// Logins to load.
    pub logins: Vec<LoginState>,
}

/// A page a session is on, or is about to open.
#[derive(Clone, Copy, Debug)]
pub struct Visit<'a> {
    /// The page's host.
    pub host: &'a str,
    /// The session; `None` before there is one.
    pub browser_session_id: Option<&'a str>,
    /// The access the session was opened with.
    pub revision: i64,
}

/// The agent asks its owner to take the browser over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnerAsk<'a> {
    /// Names the request; the same in its reminder.
    pub request_id: &'a str,
    /// What the owner is asked to do, in the agent's words.
    pub reason: &'a str,
    /// Whether they were asked before and have not come.
    pub reminder: bool,
}

/// The rules of one caller's sessions. Asked anew before every step.
pub trait BrowserAccess: Send + Sync {
    /// What a session opened now may load.
    fn for_new_session(&self) -> impl Future<Output = Result<SessionAccess, PackageError>> + Send;

    /// The names of the services the owner connected, which are used instead
    /// of their websites.
    fn connected_services(&self) -> impl Future<Output = Result<Vec<String>, PackageError>> + Send;

    /// Whether the agent may act on a page.
    fn check(&self, visit: Visit<'_>) -> impl Future<Output = Result<(), PackageError>> + Send;

    /// The site a person signed in to on a page they hand back, or `None` when
    /// these sessions keep no logins. Fails where they may not hand back.
    fn login_site(
        &self,
        visit: Visit<'_>,
    ) -> impl Future<Output = Result<Option<String>, PackageError>> + Send;

    /// Keep a login for the next session.
    fn save_login(
        &self,
        visit: Visit<'_>,
        login: &LoginState,
    ) -> impl Future<Output = Result<(), PackageError>> + Send;

    /// Tell the owner a session waits for them to watch.
    fn call_owner(&self, visit: Visit<'_>)
    -> impl Future<Output = Result<(), PackageError>> + Send;

    /// Tell the owner the agent asks them to take the browser over.
    fn ask_owner(
        &self,
        visit: Visit<'_>,
        ask: OwnerAsk<'_>,
    ) -> impl Future<Output = Result<(), PackageError>> + Send;

    /// Whether the agent may run scripts of its own. A script reads the logins
    /// a page keeps in storage, and changes a site however it is asked about.
    fn allows_scripts(&self) -> bool;
}

/// Sessions of the extension itself, on the hosts its setting lists.
#[derive(Clone, Debug)]
pub struct ListedHosts(pub Vec<String>);

impl BrowserAccess for ListedHosts {
    async fn for_new_session(&self) -> Result<SessionAccess, PackageError> {
        Ok(SessionAccess {
            allowed_hosts: self.0.clone(),
            ..SessionAccess::default()
        })
    }

    async fn connected_services(&self) -> Result<Vec<String>, PackageError> {
        Ok(Vec::new())
    }

    async fn check(&self, visit: Visit<'_>) -> Result<(), PackageError> {
        if self.0.iter().any(|pattern| matches(visit.host, pattern)) {
            return Ok(());
        }
        Err(PackageError::new(
            "host_not_allowed",
            format!("host '{}' is not in allowed-hosts", visit.host),
        ))
    }

    async fn login_site(&self, visit: Visit<'_>) -> Result<Option<String>, PackageError> {
        self.check(visit).await.map(|()| None)
    }

    async fn save_login(&self, _: Visit<'_>, _: &LoginState) -> Result<(), PackageError> {
        Ok(())
    }

    async fn call_owner(&self, _: Visit<'_>) -> Result<(), PackageError> {
        Ok(())
    }

    async fn ask_owner(&self, _: Visit<'_>, _: OwnerAsk<'_>) -> Result<(), PackageError> {
        Ok(())
    }

    fn allows_scripts(&self) -> bool {
        true
    }
}

fn matches(host: &str, pattern: &str) -> bool {
    let pattern = pattern.trim().to_ascii_lowercase();
    match pattern.strip_prefix("*.") {
        Some(parent) => host != parent && is_under(host, parent),
        None => !pattern.is_empty() && host == pattern,
    }
}

/// Whether the domain name `name` is `parent` or lies under it.
fn is_under(name: &str, parent: &str) -> bool {
    !parent.is_empty()
        && name
            .strip_suffix(parent)
            .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

/// The host of an `http` or `https` address, in lowercase and without a
/// trailing dot. An address a browser could read differently is refused, so
/// what is checked here is where the browser goes.
pub fn page_host(raw_url: &str) -> Result<String, PackageError> {
    let refused = |detail| PackageError::new("host_not_allowed", detail);
    let url = raw_url.trim();
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))
        .ok_or_else(|| refused("only http and https URLs are permitted"))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let bracketed = authority
        .strip_prefix('[')
        .and_then(|address| address.split_once(']'));
    let (host, port) = bracketed.unwrap_or_else(|| {
        let colon = authority.find(':').unwrap_or(authority.len());
        authority.split_at(colon)
    });
    // A backslash, a control character or a percent sign in the host is where
    // parsers part ways, and a name in other letters is one more spelling.
    let plain = |byte: u8| {
        byte.is_ascii_alphanumeric()
            || matches!(byte, b'.' | b'-' | b'_')
            || (bracketed.is_some() && byte == b':')
    };
    let port_is_plain = port.is_empty()
        || port
            .strip_prefix(':')
            .is_some_and(|digits| digits.bytes().all(|byte| byte.is_ascii_digit()));
    if host.is_empty() || !host.bytes().all(plain) || !port_is_plain {
        return Err(refused("URL host is missing or malformed"));
    }
    let host = host.strip_suffix('.').unwrap_or(host);
    Ok(host.to_ascii_lowercase())
}

/// An address without what may follow the path. After a sign-in that part can
/// hold a code or a token.
pub(super) fn without_query(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or("")
}

/// `login` with only what a browser would send to `site` or keep under it: a
/// login for one site must not carry another's.
pub(super) fn login_of_site(mut login: LoginState, site: &str) -> LoginState {
    login.cookies.retain(|cookie| {
        let domain = cookie.domain.trim_start_matches('.').to_ascii_lowercase();
        is_under(&domain, site) || is_under(site, &domain)
    });
    login
        .storage
        .retain(|origin| page_host(&origin.origin).is_ok_and(|host| is_under(&host, site)));
    login
}

/// Services whose website is not called by their name.
const WEBSITES_BY_SERVICE: &[(&str, &[&str])] = &[
    ("gmail", &["mail.google.com"]),
    (
        "outlook",
        &[
            "outlook.live.com",
            "outlook.office.com",
            "outlook.office365.com",
        ],
    ),
];

/// The connected service whose website `host` is, if any: "Linear" for
/// `linear.app`, "Google Drive" for `drive.google.com`. `services` are names as
/// the owner sees them; an account after the name is ignored.
#[must_use]
pub fn connected_service_for<'a>(host: &str, services: &'a [String]) -> Option<&'a str> {
    let labels: Vec<&str> = host.split('.').collect();
    // The last label is never what a site is called.
    let names = &labels[..labels.len().saturating_sub(1)];
    services.iter().map(String::as_str).find(|service| {
        let words: Vec<String> = service
            .split_whitespace()
            .filter(|word| !word.contains('@'))
            .map(|word| {
                word.chars()
                    .filter(|character| character.is_alphanumeric())
                    .collect::<String>()
                    .to_lowercase()
            })
            .filter(|word| !word.is_empty())
            .collect();
        let named = !words.is_empty() && words.iter().all(|word| names.contains(&word.as_str()));
        let joined = names.contains(&words.concat().as_str());
        let listed = WEBSITES_BY_SERVICE
            .iter()
            .any(|(name, hosts)| words == [*name] && hosts.contains(&host));
        named || joined || listed
    })
}

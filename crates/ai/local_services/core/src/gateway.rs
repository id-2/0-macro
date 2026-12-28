//! The addresses of a local installation and the gateway that serves them.
//!
//! `https://rox.local` is the app with every service under a path, exactly as
//! on the site; `https://<service>.rox.local` is one service alone. The same
//! names under `rox.localhost` work over plain HTTP, without a change to the
//! computer: browsers resolve `*.localhost` to this computer themselves and
//! treat it as secure. `rox.local` needs lines in the hosts file
//! ([`hosts_lines`]), because names under `.local` otherwise belong to
//! multicast DNS (RFC 6762) and would be asked of the whole network.
//!
//! The configuration is the same for every choice of modules, so changing the
//! choice never restarts the gateway: a service that is off answers with its
//! name and `503`.

use std::fmt::Write;

use crate::catalog::{OriginRule, Route, ServiceId};

#[cfg(test)]
mod test;

/// The app's address on this computer.
pub const DOMAIN: &str = "rox.local";
/// The same without a change to the hosts file.
pub const PLAIN_DOMAIN: &str = "rox.localhost";
/// The gateway's container.
pub const CONTAINER: &str = "rox-gateway";
/// The name of the page that shows every service's state.
pub const STATUS_HOST: &str = "services";
/// The state every page and program reads, next to the status page.
pub const STATUS_FILE: &str = "status.json";
/// The status page.
pub const STATUS_PAGE: &str = include_str!("gateway/status.html");

/// The start of the configuration. The administration port stays closed.
const GLOBAL: &str = "\
# Written by `roxd local`. Changes are lost at the next start.
{
	admin off
	skip_install_trust
	auto_https disable_redirects
}

# Any other name is refused, so a page elsewhere cannot reach the services by
# pointing its own name at this computer.
http:// {
	respond /healthz 200
	respond 421
}
";

/// What every address shares: the status page, and an answer that names the
/// service that is off.
const SHARED: &str = "\
(service_off) {
	handle_errors 502 503 504 {
		header Content-Type application/json
		header Cache-Control no-store
		respond `{\"error\":\"service-off\",\"service\":\"{vars.service}\"}` 503
	}
}

(status_page) {
	header Cache-Control no-store
	header Content-Security-Policy \"default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'\"
	root * /srv/status
	file_server
}
";

/// The name of `service`'s own address, for one that answers requests.
#[must_use]
pub fn host(service: ServiceId) -> Option<String> {
    let routed = !service.service().routes.is_empty();
    routed.then(|| format!("{service}.{DOMAIN}"))
}

/// Every name of the installation under `rox.local`.
#[must_use]
pub fn hosts() -> Vec<String> {
    [DOMAIN.to_owned(), format!("{STATUS_HOST}.{DOMAIN}")]
        .into_iter()
        .chain(ServiceId::all().filter_map(host))
        .collect()
}

/// The hosts-file lines that point the names at this computer. Printed for the
/// person or the installer to add; nothing here edits the file.
#[must_use]
pub fn hosts_lines() -> String {
    hosts()
        .iter()
        .flat_map(|name| [format!("127.0.0.1 {name}\n"), format!("::1 {name}\n")])
        .collect()
}

/// A request from the installation's own page.
const OWN_PAGE: &str =
    "{http.request.header.Origin} == {http.request.scheme} + '://' + {http.request.hostport}";

/// Pass requests on to the service. A known origin stands in for the
/// installation's own address only; a page from anywhere else keeps its real
/// origin, and the service refuses it.
fn proxy(route: &Route, indent: &str) -> String {
    let upstream = route.upstream;
    let plain = format!("{indent}reverse_proxy {upstream}\n");
    match route.origin {
        OriginRule::Service => plain,
        OriginRule::KnownAs(origin) => format!(
            "{indent}@own_page `{OWN_PAGE}`\n\
             {indent}reverse_proxy @own_page {upstream} {{\n{indent}\theader_up Origin {origin}\n{indent}}}\n{plain}"
        ),
        OriginRule::OwnPage => format!(
            "{indent}@other_page {{\n{indent}\theader Origin *\n{indent}\tnot expression `{OWN_PAGE}`\n{indent}}}\n\
             {indent}respond @other_page 403\n{plain}"
        ),
    }
}

fn path_route(text: &mut String, service: ServiceId, route: &Route) {
    let Route { prefix, strip, .. } = route;
    let name = prefix.trim_start_matches('/');
    let strip = if *strip {
        format!("\t\turi strip_prefix {prefix}\n")
    } else {
        String::new()
    };
    let _ = write!(
        text,
        "\t@{name} path {prefix} {prefix}/*\n\thandle @{name} {{\n\t\tvars service {service}\n{strip}{}\t}}\n",
        proxy(route, "\t\t")
    );
}

/// `name` over HTTPS with a certificate of this installation, and over HTTP
/// under `rox.localhost`.
fn site_names(name: Option<&str>) -> String {
    let prefix = name.map(|name| format!("{name}.")).unwrap_or_default();
    format!("https://{prefix}{DOMAIN}, http://{prefix}{PLAIN_DOMAIN}")
}

/// `rox.localhost` has no certificate, so `tls` stands on its own sites only.
fn site(text: &mut String, name: Option<&str>, body: &str) {
    let snippet = name.unwrap_or("app");
    let _ = write!(text, "\n({snippet}_site) {{\n{body}}}\n");
    let names = site_names(name);
    for (address, tls) in names.split(", ").zip(["\ttls internal\n", ""]) {
        let _ = write!(text, "{address} {{\n{tls}\timport {snippet}_site\n}}\n");
    }
}

/// The gateway's Caddyfile.
#[must_use]
pub fn caddyfile() -> String {
    let mut text = format!("{GLOBAL}\n{SHARED}");

    let mut app = String::from("\timport service_off\n\timport /etc/caddy/routes/*.caddy\n");
    for service in ServiceId::all() {
        for route in service.service().routes {
            path_route(&mut app, service, route);
        }
    }
    let _ = write!(
        app,
        "\tredir /{STATUS_HOST} /{STATUS_HOST}/\n\thandle_path /{STATUS_HOST}/* {{\n\t\timport status_page\n\t}}\n\
         \thandle {{\n\t\troot * /srv/app\n\t\ttry_files {{path}} /index.html\n\t\tfile_server\n\t}}\n"
    );
    site(&mut text, None, &app);
    site(&mut text, Some(STATUS_HOST), "\timport status_page\n");

    for service in ServiceId::all() {
        // The other paths of a service are reached at the app's address.
        let Some(route) = service.service().routes.first() else {
            continue;
        };
        let body = format!(
            "\timport service_off\n\tvars service {service}\n{}",
            proxy(route, "\t")
        );
        site(&mut text, Some(&service.to_string()), &body);
    }
    text
}

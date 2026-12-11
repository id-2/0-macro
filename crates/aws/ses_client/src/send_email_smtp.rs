//! SMTP delivery. Plaintext to a local sink (Mailpit) in local mode, or
//! authenticated TLS to a real provider (e.g. Resend on port 587) when
//! credentials and/or TLS are configured.

use std::fmt::{self, Formatter};

use anyhow::{Context, Result};
use lettre::message::{Mailbox, MultiPart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{Address, AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

/// How the SMTP connection is encrypted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SmtpTls {
    /// No TLS (local Mailpit only).
    Plaintext,
    /// Connect in plaintext, then upgrade with STARTTLS (e.g. Resend on 587).
    StartTls,
    /// TLS from the first byte (implicit TLS, usually port 465).
    Implicit,
}

/// SMTP transport settings: host/port plus optional credentials and TLS mode.
#[derive(Clone)]
pub(crate) struct SmtpConfig {
    host: String,
    port: u16,
    username: Option<String>,
    password: Option<String>,
    tls: SmtpTls,
}

impl SmtpConfig {
    /// Build settings from the raw env values. Credentials require both a
    /// username and a password; unless `SMTP_TLS` says otherwise, their
    /// presence selects STARTTLS, while their absence keeps the plaintext
    /// Mailpit behavior.
    pub(crate) fn new(
        host: String,
        port: u16,
        username: Option<String>,
        password: Option<String>,
        tls: Option<&str>,
    ) -> Self {
        let username = username.filter(|value| !value.is_empty());
        let password = password.filter(|value| !value.is_empty());
        let (username, password) = match (username, password) {
            (Some(username), Some(password)) => (Some(username), Some(password)),
            (None, None) => (None, None),
            _ => {
                tracing::warn!(
                    "SMTP_USERNAME and SMTP_PASSWORD must both be set; ignoring partial SMTP credentials"
                );
                (None, None)
            }
        };

        let tls = match parse_tls(tls) {
            Some(tls) => tls,
            None => {
                if tls.is_some_and(|value| !value.trim().is_empty()) {
                    tracing::warn!(
                        "unrecognized SMTP_TLS value; using starttls when credentials are set, otherwise plaintext"
                    );
                }
                if username.is_some() {
                    SmtpTls::StartTls
                } else {
                    SmtpTls::Plaintext
                }
            }
        };

        Self {
            host,
            port,
            username,
            password,
            tls,
        }
    }

    fn credentials(&self) -> Option<Credentials> {
        match (&self.username, &self.password) {
            (Some(username), Some(password)) => {
                Some(Credentials::new(username.clone(), password.clone()))
            }
            _ => None,
        }
    }

    /// Build the lettre transport without connecting. TLS modes pick the
    /// matching relay builder; `builder_dangerous` is reserved for plaintext.
    fn mailer(&self) -> Result<AsyncSmtpTransport<Tokio1Executor>> {
        let builder = match self.tls {
            SmtpTls::Implicit => AsyncSmtpTransport::<Tokio1Executor>::relay(self.host.as_str())
                .context("building implicit-TLS SMTP transport")?,
            SmtpTls::StartTls => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(self.host.as_str())
                .context("building STARTTLS SMTP transport")?,
            SmtpTls::Plaintext => {
                AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(self.host.as_str())
            }
        };
        let builder = builder.port(self.port);
        let builder = match self.credentials() {
            Some(credentials) => builder.credentials(credentials),
            None => builder,
        };
        Ok(builder.build())
    }
}

impl fmt::Debug for SmtpConfig {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("SmtpConfig")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("username", &self.username)
            .field("password", &self.password.as_ref().map(|_| "<redacted>"))
            .field("tls", &self.tls)
            .finish()
    }
}

fn parse_tls(value: Option<&str>) -> Option<SmtpTls> {
    match value.map(str::trim) {
        Some(value) if value.eq_ignore_ascii_case("starttls") => Some(SmtpTls::StartTls),
        Some(value)
            if value.eq_ignore_ascii_case("implicit") || value.eq_ignore_ascii_case("tls") =>
        {
            Some(SmtpTls::Implicit)
        }
        _ => None,
    }
}

/// Send a multipart plain+HTML email over SMTP using the configured auth/TLS mode.
pub(crate) async fn send_email_smtp(
    config: &SmtpConfig,
    from_email: &str,
    to_email: &str,
    subject: &str,
    content: &str,
) -> Result<()> {
    let from = mailbox(from_email).context("parsing from address")?;
    let to = mailbox(to_email).context("parsing to address")?;
    let plain = html_to_plain_text(content);

    let email = Message::builder()
        .from(from)
        .to(to)
        .subject(subject)
        .multipart(MultiPart::alternative_plain_html(plain, content.to_string()))
        .context("building SMTP message")?;

    config
        .mailer()?
        .send(email)
        .await
        .context("sending via SMTP")?;
    Ok(())
}

fn mailbox(email: &str) -> Result<Mailbox> {
    if let Ok(parsed) = email.parse::<Mailbox>() {
        return Ok(parsed);
    }
    let address: Address = email
        .parse()
        .with_context(|| format!("invalid email '{email}'"))?;
    Ok(Mailbox::new(None, address))
}

fn html_to_plain_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    let mut prev_space = false;
    for ch in html.chars() {
        match ch {
            '<' => {
                in_tag = true;
                if !out.ends_with('\n') && !out.is_empty() && !prev_space {
                    out.push(' ');
                    prev_space = true;
                }
            }
            '>' => in_tag = false,
            _ if in_tag => {}
            c if c.is_whitespace() => {
                if !prev_space && !out.is_empty() {
                    out.push(' ');
                    prev_space = true;
                }
            }
            c => {
                out.push(c);
                prev_space = false;
            }
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(username: Option<&str>, password: Option<&str>, tls: Option<&str>) -> SmtpConfig {
        SmtpConfig::new(
            "smtp.example.com".to_string(),
            587,
            username.map(str::to_string),
            password.map(str::to_string),
            tls,
        )
    }

    #[test]
    fn credentials_default_to_starttls() {
        let config = config(Some("resend"), Some("api-key"), None);
        assert_eq!(config.tls, SmtpTls::StartTls);
        assert!(config.credentials().is_some());
    }

    #[test]
    fn no_credentials_keeps_plaintext() {
        let config = config(None, None, None);
        assert_eq!(config.tls, SmtpTls::Plaintext);
        assert!(config.credentials().is_none());
    }

    #[test]
    fn explicit_tls_modes_are_parsed() {
        assert_eq!(
            config(None, None, Some("starttls")).tls,
            SmtpTls::StartTls
        );
        assert_eq!(
            config(None, None, Some("implicit")).tls,
            SmtpTls::Implicit
        );
        assert_eq!(config(None, None, Some("TLS")).tls, SmtpTls::Implicit);
    }

    #[test]
    fn partial_credentials_are_ignored() {
        for (username, password) in [(Some("resend"), None), (None, Some("api-key"))] {
            let config = config(username, password, None);
            assert_eq!(config.tls, SmtpTls::Plaintext);
            assert!(config.credentials().is_none());
        }
    }

    #[test]
    fn unrecognized_tls_falls_back_safely() {
        assert_eq!(
            config(Some("resend"), Some("api-key"), Some("bogus")).tls,
            SmtpTls::StartTls
        );
        assert_eq!(config(None, None, Some("bogus")).tls, SmtpTls::Plaintext);
    }

    #[test]
    fn mailers_build_for_every_mode() {
        for config in [
            config(None, None, None),
            config(Some("resend"), Some("api-key"), None),
            config(Some("resend"), Some("api-key"), Some("implicit")),
        ] {
            assert!(config.mailer().is_ok());
        }
    }

    #[test]
    fn debug_does_not_leak_the_password() {
        let config = config(Some("resend"), Some("super-secret-key"), None);
        let debug = format!("{config:?}");
        assert!(!debug.contains("super-secret-key"));
        assert!(debug.contains("<redacted>"));
    }

    #[test]
    fn mailbox_parses_display_name_and_bare_address() {
        let named = mailbox("Rox <no-reply@rox.one>").expect("named mailbox");
        assert_eq!(named.name.as_deref(), Some("Rox"));
        assert_eq!(named.email.to_string(), "no-reply@rox.one");

        let bare = mailbox("no-reply@rox.one").expect("bare mailbox");
        assert_eq!(bare.name, None);
        assert_eq!(bare.email.to_string(), "no-reply@rox.one");
    }

    #[test]
    fn html_to_plain_text_strips_tags_cleanly() {
        let plain = html_to_plain_text("<p>Your code:</p><div><strong>424242</strong></div>");
        assert_eq!(plain, "Your code: 424242");
    }
}

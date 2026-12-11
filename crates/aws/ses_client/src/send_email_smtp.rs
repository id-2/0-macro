//! SMTP delivery. Plaintext to a local sink (Mailpit) in local mode, or
//! authenticated TLS to a real provider (e.g. Resend on port 587) when
//! credentials and/or TLS are configured.

use std::fmt::{self, Formatter};

use anyhow::{Context, Result};
use lettre::message::Mailbox;
use lettre::message::header::ContentType;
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

/// Send an HTML email over SMTP using the configured auth/TLS mode.
pub(crate) async fn send_email_smtp(
    config: &SmtpConfig,
    from_email: &str,
    to_email: &str,
    subject: &str,
    content: &str,
) -> Result<()> {
    let from = mailbox(from_email).context("parsing from address")?;
    let to = mailbox(to_email).context("parsing to address")?;

    let email = Message::builder()
        .from(from)
        .to(to)
        .subject(subject)
        .header(ContentType::TEXT_HTML)
        .body(content.to_string())
        .context("building SMTP message")?;

    config
        .mailer()?
        .send(email)
        .await
        .context("sending via SMTP")?;
    Ok(())
}

fn mailbox(email: &str) -> Result<Mailbox> {
    let address: Address = email
        .parse()
        .with_context(|| format!("invalid email '{email}'"))?;
    Ok(Mailbox::new(None, address))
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
}

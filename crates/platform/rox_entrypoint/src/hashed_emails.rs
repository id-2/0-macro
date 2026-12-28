//! Keeps email addresses out of logs and traces.
//!
//! A user id is `macro|<email>`, and hundreds of spans and log lines record
//! one. Everything a service prints or exports passes through here, so an
//! address leaves the process only as a hash.

use opentelemetry::{Array, KeyValue, StringValue, Value, trace::Status};
use opentelemetry_sdk::{
    Resource,
    error::OTelSdkResult,
    trace::{SpanData, SpanExporter},
};
use regex::{Captures, Regex};
use sha2::{Digest as _, Sha256};
use std::{borrow::Cow, io, sync::LazyLock, time::Duration};
use tracing_subscriber::fmt::MakeWriter;

#[cfg(test)]
mod test;

/// Terminal colours and JSON escapes match first and are left alone, so an
/// address right behind one doesn't swallow part of it.
static EMAIL: LazyLock<Regex> = LazyLock::new(|| {
    let local = r#"(?:\w'\w|%2[Bb]|[^\s\x00-\x1f"'`<>|,;:()\[\]{}=/\\@&?%#])+"#;
    let label = r"[\p{L}\p{N}_-]+";
    Regex::new(&format!(
        r"(?x)
        \x1b\[[0-9;]*m | \\u[0-9a-fA-F]{{4}} | \\.
        | (?P<prefix>macro|rox) (?:\||%7[Cc])
          (?P<id_local>{local}) (?:@|%40) (?P<id_domain>{label}(?:\.{label})*)
        | (?P<local>{local}) (?:@|%40) (?P<domain>(?:{label}\.)+\p{{L}}[\p{{L}}\p{{N}}-]+)",
        local = local.replace('#', r"\#"),
    ))
    .expect("the email pattern is valid")
});

/// Replace every user id and email address in `text` with the SHA-256 of the
/// user id, the value `agent_credentials::telemetry_id` gives, so one person's
/// lines can still be found together.
fn hash_emails(text: &str) -> Cow<'_, str> {
    if !text.contains('@') && !text.contains("%40") {
        return Cow::Borrowed(text);
    }
    EMAIL.replace_all(text, |found: &Captures<'_>| {
        let part = |name| found.name(name).map(|part| part.as_str());
        let Some((local, domain)) = part("id_local")
            .zip(part("id_domain"))
            .or_else(|| part("local").zip(part("domain")))
        else {
            return found[0].to_owned();
        };
        let prefix = part("prefix").unwrap_or("macro");
        let local = local.replace("%2B", "+").replace("%2b", "+");
        let user_id = format!("{prefix}|{local}@{domain}").to_lowercase();
        format!("{:x}", Sha256::digest(user_id))
    })
}

/// Wraps a log writer or a span exporter so nothing passes with an email in it.
#[derive(Debug, Clone)]
pub(crate) struct HashedEmails<T>(pub(crate) T);

impl<'a, M: MakeWriter<'a>> MakeWriter<'a> for HashedEmails<M> {
    type Writer = HashedEmails<M::Writer>;

    fn make_writer(&'a self) -> Self::Writer {
        HashedEmails(self.0.make_writer())
    }

    fn make_writer_for(&'a self, meta: &tracing::Metadata<'_>) -> Self::Writer {
        HashedEmails(self.0.make_writer_for(meta))
    }
}

/// The log layer writes each event whole, so no address is split over two writes.
impl<W: io::Write> io::Write for HashedEmails<W> {
    fn write(&mut self, event: &[u8]) -> io::Result<usize> {
        let text = String::from_utf8_lossy(event);
        self.0.write_all(hash_emails(&text).as_bytes())?;
        Ok(event.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl<E: SpanExporter> SpanExporter for HashedEmails<E> {
    async fn export(&self, mut batch: Vec<SpanData>) -> OTelSdkResult {
        batch.iter_mut().for_each(hash_span);
        self.0.export(batch).await
    }

    fn set_resource(&mut self, resource: &Resource) {
        self.0.set_resource(resource);
    }

    fn shutdown_with_timeout(&mut self, timeout: Duration) -> OTelSdkResult {
        self.0.shutdown_with_timeout(timeout)
    }

    fn force_flush(&mut self) -> OTelSdkResult {
        self.0.force_flush()
    }
}

fn hash_span(span: &mut SpanData) {
    hash_text(&mut span.name);
    hash_attributes(&mut span.attributes);
    for event in &mut span.events.events {
        hash_text(&mut event.name);
        hash_attributes(&mut event.attributes);
    }
    for link in &mut span.links.links {
        hash_attributes(&mut link.attributes);
    }
    if let Status::Error { description } = &mut span.status {
        hash_text(description);
    }
}

fn hash_attributes(attributes: &mut [KeyValue]) {
    for attribute in attributes {
        match &mut attribute.value {
            Value::String(text) => hash_value(text),
            Value::Array(Array::String(texts)) => texts.iter_mut().for_each(hash_value),
            _ => {}
        }
    }
}

fn hash_text(text: &mut Cow<'static, str>) {
    if let Cow::Owned(hashed) = hash_emails(text) {
        *text = Cow::Owned(hashed);
    }
}

fn hash_value(text: &mut StringValue) {
    if let Cow::Owned(hashed) = hash_emails(text.as_str()) {
        *text = hashed.into();
    }
}

use super::*;

use opentelemetry::trace::{Status, Tracer as _, TracerProvider as _};
use opentelemetry_sdk::trace::{InMemorySpanExporter, SdkTracerProvider};
use std::process::Command;

const EMAIL: &str = "jane.doe+news@example.com";
const USER_ID: &str = "macro|jane.doe+news@example.com";

/// What `agent_credentials::telemetry_id` answers for [`USER_ID`].
fn hashed() -> String {
    format!("{:x}", Sha256::digest(USER_ID))
}

#[test]
fn a_user_id_and_its_email_become_the_same_hash() {
    let hash = hashed();
    for (text, expected) in [
        (format!("user_id={USER_ID}"), format!("user_id={hash}")),
        (format!("to {EMAIL}."), format!("to {hash}.")),
        (format!("<{EMAIL}>"), format!("<{hash}>")),
        ("Jane.Doe+News@Example.com".to_owned(), hash.clone()),
        (
            format!(r#"{{"user_id":"{USER_ID}","email":"{EMAIL}"}}"#),
            format!(r#"{{"user_id":"{hash}","email":"{hash}"}}"#),
        ),
        (
            "/users/macro%7Cjane.doe%2Bnews%40example.com/profile".to_owned(),
            format!("/users/{hash}/profile"),
        ),
        (
            format!("RoxUserIdStr({USER_ID}), Some(\"{EMAIL}\")"),
            format!("RoxUserIdStr({hash}), Some(\"{hash}\")"),
        ),
    ] {
        assert_eq!(hash_emails(&text), expected, "{text}");
    }
}

#[test]
fn an_id_is_hashed_even_when_its_domain_has_no_dot() {
    assert!(!hash_emails("macro|jane@localhost").contains("jane"));
    assert!(!hash_emails("rox|jane@example.com").contains("jane"));
}

#[test]
fn the_text_around_an_email_stays_as_it_was() {
    for text in [
        "no address here",
        "@rox-one/observability@1.2.3",
        "image@sha256:38681dc6",
        "postgres://127.0.0.1:5432/db",
        "Bearer @ 5",
    ] {
        assert!(matches!(hash_emails(text), Cow::Borrowed(same) if same == text));
    }
    let hash = hashed();
    assert_eq!(
        hash_emails(&format!("\u{1b}[32m{EMAIL}\u{1b}[0m")),
        format!("\u{1b}[32m{hash}\u{1b}[0m")
    );
}

#[test]
fn a_json_line_stays_valid_when_an_escape_touches_the_email() {
    for before in ["\n", "\t", "\"", "\\", "\u{1}"] {
        let line = serde_json::json!({ "message": format!("{before}{EMAIL}{before}") }).to_string();
        let out = hash_emails(&line).into_owned();
        assert!(!out.contains("example.com"), "{out}");
        let parsed: serde_json::Value = serde_json::from_str(&out).expect("valid JSON");
        assert_eq!(
            parsed["message"],
            format!("{before}{}{before}", hashed()),
            "{line}"
        );
    }
}

#[test]
fn exported_spans_carry_no_email() {
    let exporter = InMemorySpanExporter::default();
    let provider = SdkTracerProvider::builder()
        .with_simple_exporter(HashedEmails(exporter.clone()))
        .build();
    let tracer = provider.tracer("hashed-emails");
    tracer.in_span(format!("load {USER_ID}"), |cx| {
        use opentelemetry::trace::TraceContextExt as _;
        let span = cx.span();
        span.set_attribute(KeyValue::new("user_id", USER_ID));
        span.set_attribute(KeyValue::new("rows", 3));
        span.set_attribute(KeyValue::new(
            "recipients",
            Value::Array(Array::String(vec![EMAIL.into()])),
        ));
        span.add_event(
            format!("failed for {EMAIL}"),
            vec![KeyValue::new("exception.message", format!("no {USER_ID}"))],
        );
        span.set_status(Status::error(format!("no {USER_ID}")));
    });

    let spans = exporter.get_finished_spans().expect("a finished span");
    let shown = format!("{spans:?}");
    assert!(!shown.contains("example.com"), "{shown}");
    let hash = hashed();
    let span = &spans[0];
    assert_eq!(span.name, format!("load {hash}"));
    assert_eq!(span.attributes[0], KeyValue::new("user_id", hash.clone()));
    assert_eq!(span.attributes[1], KeyValue::new("rows", 3));
    assert_eq!(span.status, Status::error(format!("no {hash}")));
}

/// Only runs as the child of the test below, as `init` is once per process.
#[tokio::test]
#[ignore = "run by a_started_service_prints_no_email"]
async fn started_service() {
    let entrypoint = crate::RoxEntrypoint::default().init();
    let user_id = USER_ID;
    tracing::info_span!("load_profile", %user_id).in_scope(|| {
        tracing::info!(email = EMAIL, "loaded the profile of {user_id}");
        tracing::error!(error = ?format!("no row for {user_id}"), "lookup failed");
    });
    drop(entrypoint);
}

#[test]
fn a_started_service_prints_no_email() {
    for environment in ["local", "dev", "prd"] {
        let output = Command::new(std::env::current_exe().expect("the test binary"))
            .args([
                "--ignored",
                "--exact",
                "--nocapture",
                "hashed_emails::test::started_service",
            ])
            .env("ENVIRONMENT", environment)
            .env("RUST_LOG", "info")
            .env_remove("OTEL_EXPORTER_OTLP_ENDPOINT")
            .output()
            .expect("the child should run");
        let printed = String::from_utf8_lossy(&output.stdout).into_owned()
            + &String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{environment}: {printed}");
        assert!(
            printed.contains("lookup failed"),
            "{environment}: {printed}"
        );
        assert!(printed.contains(&hashed()), "{environment}: {printed}");
        assert!(!printed.contains("example.com"), "{environment}: {printed}");
    }
}

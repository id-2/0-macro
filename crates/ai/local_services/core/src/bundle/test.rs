use super::*;

const MANIFEST: &str = r#"{
    "schema": 1, "version": "1.0", "project": "rox-local", "composeFiles": ["compose.yml"],
    "gateway": { "image": "caddy:2.10.2-alpine", "network": "default" },
    "dataFormats": { "live-text": "wrangler-4.110" }
}"#;

fn formats(text: &str) -> DataFormats {
    serde_json::from_str(text).unwrap()
}

#[test]
fn reads_a_manifest_and_names_a_foreign_layout() {
    let bundle = Bundle::parse(MANIFEST).unwrap();
    assert_eq!(
        (bundle.gateway.https_port, bundle.gateway.http_port),
        (443, 80)
    );
    let newer = MANIFEST.replace("\"schema\": 1", "\"schema\": 9");
    assert_eq!(Bundle::parse(&newer), Err(BundleError::OtherSchema(9)));
    assert!(matches!(
        Bundle::parse("{}"),
        Err(BundleError::Unreadable(_))
    ));
}

#[test]
fn data_of_another_format_blocks_only_its_own_service() {
    let bundle = Bundle::parse(MANIFEST).unwrap();
    let old = formats(r#"{ "live-text": "wrangler-4.102" }"#);
    let refused = old.check(&bundle, &[ServiceId::Database, ServiceId::LiveText]);
    assert_eq!(refused.unwrap_err().service, ServiceId::LiveText);
    assert_eq!(old.check(&bundle, &[ServiceId::Database]), Ok(()));

    let accepted = old.started(&bundle, &[ServiceId::LiveText]);
    assert_eq!(accepted.check(&bundle, &[ServiceId::LiveText]), Ok(()));
}

#[test]
fn a_first_start_records_the_format() {
    let bundle = Bundle::parse(MANIFEST).unwrap();
    let first = DataFormats::default();
    assert_eq!(first.check(&bundle, &[ServiceId::LiveText]), Ok(()));
    let recorded = first.started(&bundle, &[ServiceId::LiveText, ServiceId::Cache]);
    assert_eq!(recorded, formats(r#"{ "live-text": "wrangler-4.110" }"#));
}

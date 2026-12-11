use super::*;
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use ed25519_dalek::{Signer, SigningKey};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

struct FakeCatalogHost {
    now: u64,
    curator: bool,
    permissions: BTreeSet<String>,
    max_bytes: usize,
    sources: Vec<CatalogSourceConfig>,
    responses: BTreeMap<String, (Vec<u8>, Option<Vec<u8>>)>,
    storage: BTreeMap<String, Value>,
    curator_drafts: Vec<CuratorDraft>,
    main_marketplace_published: Vec<String>,
    audit_denies: Vec<AuditDenyEvent>,
    fetch_count: usize,
}

impl FakeCatalogHost {
    fn new(
        url: &str,
        signing_key: &SigningKey,
        index_bytes: Vec<u8>,
        sig: Option<Vec<u8>>,
    ) -> Self {
        let pk_b64 = B64.encode(signing_key.verifying_key().to_bytes());
        let mut responses = BTreeMap::new();
        responses.insert(url.to_owned(), (index_bytes, sig));
        Self {
            now: 1_700_000_000,
            curator: true,
            permissions: BTreeSet::from([
                "network.connect".to_owned(),
                "profile.read".to_owned(),
                "profile.write".to_owned(),
            ]),
            max_bytes: DEFAULT_MAX_INDEX_BYTES,
            sources: vec![CatalogSourceConfig {
                url: url.to_owned(),
                public_key_base64: pk_b64,
                title: Some("Partner index".to_owned()),
            }],
            responses,
            storage: BTreeMap::new(),
            curator_drafts: Vec::new(),
            main_marketplace_published: vec![
                "rox.team-tasks".to_owned(),
                "rox.work-progress".to_owned(),
            ],
            audit_denies: Vec::new(),
            fetch_count: 0,
        }
    }
}

impl CatalogSourcesHost for FakeCatalogHost {
    fn now_secs(&self) -> u64 {
        self.now
    }
    fn is_curator(&self) -> bool {
        self.curator
    }
    fn has_permission(&self, capability: &str) -> bool {
        self.permissions.contains(capability)
    }
    fn max_index_bytes(&self) -> usize {
        self.max_bytes
    }
    fn configured_sources(&self) -> Vec<CatalogSourceConfig> {
        self.sources.clone()
    }
    fn storage_get(&self, key: &str) -> Option<Value> {
        self.storage.get(key).cloned()
    }
    fn storage_set(&mut self, key: &str, value: Value) -> Result<(), PackageError> {
        self.storage.insert(key.to_owned(), value);
        Ok(())
    }
    fn storage_delete(&mut self, key: &str) -> Result<(), PackageError> {
        self.storage.remove(key);
        Ok(())
    }
    fn storage_list(&self, prefix: &str) -> Vec<String> {
        self.storage
            .keys()
            .filter(|k| k.starts_with(prefix))
            .cloned()
            .collect()
    }
    fn fetch_signed_index(
        &mut self,
        url: &str,
    ) -> Result<(Vec<u8>, Option<Vec<u8>>), PackageError> {
        self.fetch_count += 1;
        self.responses
            .get(url)
            .cloned()
            .ok_or_else(|| PackageError::new("catalog-sources/fetch-failed", "not found"))
    }
    fn stage_curator_draft(&mut self, draft: CuratorDraft) -> Result<(), PackageError> {
        self.curator_drafts.push(draft);
        Ok(())
    }
    fn list_curator_drafts(&self) -> Vec<CuratorDraft> {
        self.curator_drafts.clone()
    }
    fn record_audit_deny(&mut self, event: AuditDenyEvent) {
        self.audit_denies.push(event);
    }
}

fn test_signing_key() -> SigningKey {
    SigningKey::from_bytes(&[7u8; 32])
}

fn sample_index_bytes() -> Vec<u8> {
    serde_json::to_vec(&ExternalIndexDocument {
        format_version: 1,
        entries: vec![
            ExternalIndexEntry {
                package_id: "partner.alpha".to_owned(),
                version: "1.0.0".to_owned(),
                title: "Alpha Tool".to_owned(),
                license: "MIT".to_owned(),
            },
            ExternalIndexEntry {
                package_id: "partner.beta".to_owned(),
                version: "1.2.0".to_owned(),
                title: "Beta Tool".to_owned(),
                license: "Apache-2.0".to_owned(),
            },
        ],
    })
    .unwrap()
}

#[test]
fn acceptance_signed_index_stages_curator_drafts_only_without_auto_publish() {
    let key = test_signing_key();
    let bytes = sample_index_bytes();
    let sig = key.sign(&bytes).to_bytes().to_vec();
    let url = "https://catalog.example.com/index.json";
    let mut host = FakeCatalogHost::new(url, &key, bytes, Some(sig));

    let drafts =
        CatalogSources::import_index(&mut host, url, false).expect("import valid signed index");
    assert_eq!(drafts.len(), 2);
    assert!(drafts.iter().all(|d| d.status == DraftStatus::Draft));
    assert!(
        drafts
            .iter()
            .all(|d| d.content_sha256.starts_with("sha256:"))
    );
    assert_eq!(host.curator_drafts.len(), 2);
    // Main Rox Marketplace storefront was NOT mutated or auto-published
    assert_eq!(
        host.main_marketplace_published,
        vec!["rox.team-tasks".to_owned(), "rox.work-progress".to_owned()]
    );
}

#[test]
fn negative_tampered_byte_and_non_curator_rejected_with_zero_drafts() {
    let key = test_signing_key();
    let mut bytes = sample_index_bytes();
    let sig = key.sign(&bytes).to_bytes().to_vec();
    // Flip 1 byte after signing
    bytes[0] ^= 0x01;
    let url = "https://catalog.example.com/index.json";
    let mut host = FakeCatalogHost::new(url, &key, bytes, Some(sig));

    let err = CatalogSources::import_index(&mut host, url, false)
        .expect_err("tampered payload must fail verification");
    assert_eq!(err.code, "catalog-sources/signature-invalid");
    assert!(host.curator_drafts.is_empty());
    assert_eq!(host.audit_denies.len(), 1);
    assert_eq!(host.audit_denies[0].decision, "deny");

    // Non-curator caller rejected before network fetch
    let valid_bytes = sample_index_bytes();
    let valid_sig = key.sign(&valid_bytes).to_bytes().to_vec();
    let mut non_curator = FakeCatalogHost::new(url, &key, valid_bytes, Some(valid_sig));
    non_curator.curator = false;
    let nc_err = CatalogSources::import_index(&mut non_curator, url, false)
        .expect_err("non-curator must fail");
    assert_eq!(nc_err.code, "catalog-sources/not-curator");
    assert_eq!(non_curator.fetch_count, 0);
}

#[test]
fn cleanup_delete_data_keeps_main_marketplace_and_existing_drafts_and_010_compat() {
    let key = test_signing_key();
    let bytes = sample_index_bytes();
    let sig = key.sign(&bytes).to_bytes().to_vec();
    let url = "https://catalog.example.com/index.json";
    let mut host = FakeCatalogHost::new(url, &key, bytes, Some(sig));

    let staged = previous::import_index(&mut host, url, false).expect("0.1.0 compat");
    assert_eq!(staged.len(), 2);

    // delete-data removes only extension's own sync metadata
    let removed = CatalogSources::delete_data(&mut host).expect("delete-data");
    assert_eq!(removed, 1);
    assert!(host.storage_list("sources/").is_empty());
    // Main Rox Marketplace and already-staged curator drafts remain intact
    assert_eq!(host.main_marketplace_published.len(), 2);
    assert_eq!(host.curator_drafts.len(), 2);
}

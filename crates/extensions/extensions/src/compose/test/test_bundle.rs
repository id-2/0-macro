//! The signed test bundle over the product path: catalog, plan, consent, install, enable, read
//! and remove, with the catalog the `test-catalog` command writes.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use extension_catalog::error::{CatalogError, TrustFailure};
use extension_catalog::model::{SignatureContext, TrustDomain, TrustRoots};
use extension_catalog::signature::CatalogSigningKey;
use sha2::{Digest, Sha256};

use super::*;
use crate::compose::test_bundle::TEST_BUNDLE_ID;
use crate::compose::{CatalogLoadError, CatalogLoadOptions};
use crate::inbound::http::model::{
    Application as WireApplication, ApplyRequest, Change as WireChange, ChangeKind as WireKind,
    ConsentRequirement,
};
use crate::inbound::http::ports::{ErrorCode as WireCode, PortError as WirePortError};

const RELEASE: &str = "0.1.0";

struct TempCatalog(PathBuf);

impl TempCatalog {
    fn write() -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let out = std::env::temp_dir().join(format!("rox-test-catalog-{}", Uuid::now_v7()));
        let args = ["test-catalog", "--out", out.to_str().unwrap()];
        let code = extension_catalog::cli::run(
            &root.canonicalize().unwrap(),
            args.map(str::to_owned).to_vec(),
        );
        assert_eq!(code, ExitCode::SUCCESS);
        Self(out)
    }

    fn load(&self, allow_test_domain: bool) -> Result<BuiltinCatalog, CatalogLoadError> {
        BuiltinCatalog::from_repo_extensions_dir(
            &self.0,
            CatalogLoadOptions {
                allow_test_domain,
                ..CatalogLoadOptions::default()
            },
        )
    }

    fn replace(&self, file: &str, from: &str, to: &str) {
        let path = self.0.join(TEST_BUNDLE_ID).join(file);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(from));
        std::fs::write(path, text.replace(from, to)).unwrap();
    }
}

/// Signs the index again, with the same content, in the production domain.
fn sign_for_production(files: &TempCatalog) {
    let index = files.0.join("index/index.json");
    let text = std::fs::read_to_string(&index).unwrap();
    let production = text.replace(
        "\"trustDomain\": \"test\"",
        "\"trustDomain\": \"production\"",
    );
    assert_ne!(text, production);
    let parsed: serde_json::Value = serde_json::from_str(&production).unwrap();
    let catalog_id = parsed["catalogId"].as_str().unwrap();

    let key = CatalogSigningKey::generate(TrustDomain::Production);
    let signature = key.sign(
        SignatureContext::Index,
        catalog_id,
        parsed["sequence"].as_u64().unwrap(),
        production.as_bytes(),
    );
    let roots = TrustRoots {
        schema_version: 1,
        keys: vec![key.trust_root(catalog_id, Utc::now() - chrono::TimeDelta::days(1))],
    };
    let write = |path: &str, value: serde_json::Value| {
        std::fs::write(files.0.join(path), value.to_string()).unwrap();
    };
    std::fs::write(&index, &production).unwrap();
    write(
        "index/index.json.sig",
        serde_json::to_value(signature).unwrap(),
    );
    write("trust/roots.json", serde_json::to_value(roots).unwrap());
    for file in ["index/revocations.json", "index/revocations.json.sig"] {
        std::fs::remove_file(files.0.join(file)).unwrap();
    }
}

impl Drop for TempCatalog {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn bundle_id() -> PackageId {
    pkg(TEST_BUNDLE_ID)
}

#[test]
fn a_test_signed_catalog_carries_the_bundle_only_where_the_test_domain_is_accepted() {
    let files = TempCatalog::write();

    let catalog = files.load(true).unwrap();
    let bundle = catalog
        .test_bundle_of(&bundle_id(), &ver(RELEASE))
        .expect("the bundle is served locally");
    assert_eq!(
        bundle.worker_sha256,
        hex::encode(Sha256::digest(&bundle.worker_source))
    );
    assert_eq!(bundle.manifest["id"], TEST_BUNDLE_ID);

    // With a production root present, what refuses the catalog is its domain.
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../extensions/trust/roots.json"),
        files.0.join("trust/roots.json"),
    )
    .unwrap();
    assert!(matches!(
        files.load(false),
        Err(CatalogLoadError::Catalog(CatalogError::TrustFailed(
            TrustFailure::WrongDomain { .. }
        )))
    ));
}

#[test]
fn a_production_signed_catalog_never_hands_out_code() {
    let files = TempCatalog::write();
    sign_for_production(&files);

    for allow_test_domain in [false, true] {
        let catalog = files.load(allow_test_domain).unwrap();
        assert!(catalog.current_of(&bundle_id()).is_some());
        assert!(
            catalog
                .test_bundle_of(&bundle_id(), &ver(RELEASE))
                .is_none()
        );
    }
}

#[test]
fn files_that_differ_from_the_signed_release_are_refused() {
    let worker = TempCatalog::write();
    worker.replace("worker.js", "tasks.list", "tasks.update");
    assert!(matches!(
        worker.load(true),
        Err(CatalogLoadError::TestBundleInvalid(_))
    ));

    let manifest = TempCatalog::write();
    manifest.replace("rox-extension.json", "tasks.read", "tasks.write");
    assert!(matches!(
        manifest.load(true),
        Err(CatalogLoadError::TestBundleInvalid(_))
    ));

    let record = TempCatalog::write();
    let old = hex::encode(Sha256::digest(
        std::fs::read(record.0.join(TEST_BUNDLE_ID).join("worker.js")).unwrap(),
    ));
    record.replace("release.json", &old, &"0".repeat(64));
    assert!(matches!(
        record.load(true),
        Err(CatalogLoadError::TestBundleInvalid(_))
    ));
}

#[test]
fn the_committed_catalog_carries_no_test_bundle() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../extensions");
    let options = CatalogLoadOptions {
        allow_test_domain: true,
        ..CatalogLoadOptions::default()
    };
    let now = Utc.with_ymd_and_hms(2026, 12, 23, 0, 0, 0).unwrap();
    let catalog = BuiltinCatalog::from_repo_extensions_dir_at(&dir, options, now).unwrap();
    assert!(catalog.current_of(&bundle_id()).is_none());
    assert!(
        catalog
            .test_bundle_of(&bundle_id(), &ver(RELEASE))
            .is_none()
    );
}

async fn planned(
    http: &HttpLifecycle,
    caller: &HttpCaller,
    profile: Uuid,
    kind: WireKind,
) -> (ApplyRequest, ConsentRequirement) {
    let change = WireChange {
        kind,
        package_id: TEST_BUNDLE_ID.to_owned(),
        version: None,
        parts: None,
        capabilities: None,
        settings: None,
        ttl: None,
        bot: None,
    };
    let plan = http.plan(caller, profile, vec![change]).await.unwrap();
    (
        ApplyRequest {
            plan_id: plan.plan_id,
            digest: plan.digest,
        },
        plan.consent,
    )
}

async fn change(http: &HttpLifecycle, caller: &HttpCaller, profile: Uuid, kind: WireKind) {
    let (confirm, consent) = planned(http, caller, profile, kind).await;
    if consent == ConsentRequirement::Required {
        http.consent(caller, profile, confirm.plan_id, &confirm.digest)
            .await
            .unwrap();
    }
    let outcome = http
        .apply(caller, profile, TEST_BUNDLE_ID, kind, confirm)
        .await
        .unwrap();
    assert_eq!(outcome.application, WireApplication::Applied);
}

fn assert_unknown<T: std::fmt::Debug>(result: Result<T, WirePortError>) {
    assert_eq!(result.unwrap_err().code, WireCode::UnknownPackage);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn the_bundle_is_readable_only_between_enable_and_remove(pool: PgPool) {
    insert_user(&pool, ALICE, 1).await;
    insert_user(&pool, BOB, 2).await;
    let files = TempCatalog::write();
    let platform = Arc::new(Platform::postgres(
        pool,
        files.load(true).unwrap(),
        TestCallerRights::all(),
    ));
    let http = HttpLifecycle::new(platform);
    let alice = HttpCaller {
        user_id: uid(ALICE),
    };
    let bob = HttpCaller { user_id: uid(BOB) };
    let profile = http.profiles(&alice).await.unwrap()[0].profile_id;
    let detail = http
        .package(&alice, TEST_BUNDLE_ID, Some(profile))
        .await
        .unwrap();
    assert_eq!(detail.item.manifest.unwrap()["id"], TEST_BUNDLE_ID);
    let read = |caller| http.test_bundle(caller, TEST_BUNDLE_ID, RELEASE);

    let (confirm, consent) = planned(&http, &alice, profile, WireKind::Install).await;
    assert_eq!(consent, ConsentRequirement::Required);
    let refused = http
        .apply(&alice, profile, TEST_BUNDLE_ID, WireKind::Install, confirm)
        .await
        .unwrap();
    assert_eq!(refused.application, WireApplication::Refused);
    assert_eq!(refused.code.as_deref(), Some("consent_missing"));
    assert_unknown(read(&alice).await);

    change(&http, &alice, profile, WireKind::Install).await;
    change(&http, &alice, profile, WireKind::Enable).await;
    let bundle = read(&alice).await.unwrap();
    assert_eq!(
        bundle.worker_sha256,
        hex::encode(Sha256::digest(&bundle.worker_source))
    );
    let set = http.effective(&alice).await.unwrap();
    assert_eq!(set.packages[0].granted_capabilities, ["tasks.read"]);
    assert_unknown(read(&bob).await);
    assert_unknown(http.test_bundle(&alice, TEST_BUNDLE_ID, "0.2.0").await);

    change(&http, &alice, profile, WireKind::Disable).await;
    assert_unknown(read(&alice).await);

    change(&http, &alice, profile, WireKind::Enable).await;
    change(&http, &alice, profile, WireKind::Remove).await;
    assert_unknown(read(&alice).await);
    assert!(http.effective(&alice).await.unwrap().packages.is_empty());
}

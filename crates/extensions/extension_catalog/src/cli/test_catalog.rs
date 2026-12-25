//! `test-catalog`: a signed catalog of the one test bundle, for a local stack.
//!
//! The output directory has the layout `document_storage_service` reads from
//! `EXTENSIONS_CATALOG_DIR`. A fresh `test` key signs both documents and is then dropped, so the
//! directory holds only its public half. Outside the local environment the service refuses the
//! `test` domain.

use super::*;

/// The only package the command publishes.
const TEST_BUNDLE_ID: &str = "rox.test-bundle";
const CATALOG_ID: &str = "rox-local-test";
const VALID_DAYS: i64 = 7;

pub(super) fn write(
    layout: &Layout,
    out: &Path,
    now: DateTime<Utc>,
) -> Result<Vec<CatalogError>, CatalogError> {
    ensure_outside_repository(out, &layout.root)?;
    let source = layout.extensions().join("testdata").join(TEST_BUNDLE_ID);
    let package = source.join("package");

    let manifest = ManifestFacts::parse_validated(&read(&package.join("rox-extension.json"))?)?;
    let listing: PackageListing = from_json(&read(&source.join("listing.json"))?, "listing")?;
    let conflicts = release::check_listing_against_manifest(&listing, &manifest);
    if !conflicts.is_empty() {
        return Ok(conflicts);
    }

    let files = release::collect_tree("web", &package)?;
    let packed = release::pack_release(&manifest, files, &ArchiveLimits::default())?;
    let record = to_canonical_json(&packed.record)?;

    let identity = CatalogIdentity {
        catalog_id: CATALOG_ID.to_owned(),
        trust_domain: TrustDomain::Test,
    };
    let input = PublishInput {
        record: &packed.record,
        listing: &listing,
        decision: Decision {
            curator: "local-test".to_owned(),
            decided_at: now,
            evidence_sha256: Sha256Hex::digest(&record),
        },
    };
    let validity = TimeDelta::days(VALID_DAYS);
    let outcome = match publish::publish(None, &identity, &[input], now, validity) {
        Ok(outcome) => outcome,
        Err(findings) => return Ok(findings),
    };
    let index = to_canonical_json(&outcome.index)?;
    let list = publish::empty_revocations(&identity, now, validity);
    let revocations = to_canonical_json(&list)?;

    let key = CatalogSigningKey::generate_test();
    let index_sig = key.sign(
        SignatureContext::Index,
        CATALOG_ID,
        outcome.index.sequence,
        &index,
    );
    let revocations_sig = key.sign(
        SignatureContext::Revocations,
        CATALOG_ID,
        list.sequence,
        &revocations,
    );
    let root = key.trust_root(CATALOG_ID, now - TimeDelta::days(1));

    let target = out.join(TEST_BUNDLE_ID);
    for file in &packed.record.files {
        let name = file.path.strip_prefix("web/").unwrap_or(&file.path);
        write_if_changed(&target.join(name), &read(&package.join(name))?)?;
    }
    for (path, bytes) in [
        (target.join("release.json"), record),
        (out.join("index/index.json"), index),
        (
            out.join("index/index.json.sig"),
            to_canonical_json(&index_sig)?,
        ),
        (out.join("index/revocations.json"), revocations),
        (
            out.join("index/revocations.json.sig"),
            to_canonical_json(&revocations_sig)?,
        ),
        (
            out.join("trust/test-trust-root.json"),
            to_canonical_json(&root)?,
        ),
    ] {
        write_if_changed(&path, &bytes)?;
    }
    eprintln!(
        "start the local stack with ROX_LOCAL_EXTENSIONS_CATALOG={}",
        out.display()
    );

    Ok(Vec::new())
}

//! `keygen`, `renew` and `expiry`: the production key and the routine that keeps the signed
//! catalog inside its validity period. The private key is read from or written to a file
//! outside the repository and never printed.

use std::path::Path;

use chrono::{DateTime, TimeDelta, Utc};

use super::{DocumentArg, Layout, ensure_listed, read, read_optional, sign, write_if_changed};
use crate::canonical::{from_json, to_canonical_json};
use crate::error::CatalogError;
use crate::model::{Index, RevocationList, SCHEMA_VERSION, TrustDomain, TrustRoots};
use crate::publish::{PreviousDocument, Validity};
use crate::renewal;
use crate::signature::{CatalogSigningKey, ensure_outside_repository};

pub(super) fn keygen(
    layout: &Layout,
    trust_domain: TrustDomain,
    out: &Path,
    catalog_id: &str,
    now: DateTime<Utc>,
) -> Result<Vec<CatalogError>, CatalogError> {
    if trust_domain == TrustDomain::Test {
        return Err(CatalogError::Usage(
            "test keys are generated per build: use `sign --ephemeral-test-key`".to_owned(),
        ));
    }
    ensure_outside_repository(out, &layout.root)?;
    if out.exists() {
        return Err(CatalogError::Usage(format!(
            "{} exists; a signing key is never replaced",
            out.display()
        )));
    }

    let mut roots = match read_optional(&layout.roots())? {
        Some(bytes) => from_json::<TrustRoots>(&bytes, "roots.json")?,
        None => TrustRoots {
            schema_version: SCHEMA_VERSION,
            keys: Vec::new(),
        },
    };

    let key = CatalogSigningKey::generate(trust_domain);
    if roots.keys.iter().any(|root| root.key_id == key.key_id()) {
        return Err(CatalogError::Internal(format!(
            "key ID {} is already in roots.json",
            key.key_id()
        )));
    }
    roots.keys.push(key.trust_root(catalog_id, now));
    let roots_bytes = to_canonical_json(&roots)?;

    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|err| CatalogError::Internal(format!("{}: {err}", parent.display())))?;
    }
    key.write_key_file(out, &layout.root)?;
    write_if_changed(&layout.roots(), &roots_bytes)?;

    eprintln!(
        "created {} key {} for catalog {catalog_id}; move {} to the secret store and delete it here",
        trust_domain.as_str(),
        key.key_id(),
        out.display()
    );

    Ok(Vec::new())
}

pub(super) fn renew(
    layout: &Layout,
    signing_key_file: &Path,
    if_within: Option<TimeDelta>,
    validity: Validity,
    now: DateTime<Utc>,
) -> Result<Vec<CatalogError>, CatalogError> {
    let key = CatalogSigningKey::read_key_file(signing_key_file, &layout.root)?;

    let index_path = layout.document(DocumentArg::Index);
    let list_path = layout.document(DocumentArg::Revocations);
    let index_bytes = read(&index_path)?;
    let index: Index = from_json(&index_bytes, "index.json")?;
    let list: RevocationList = from_json(&read(&list_path)?, "revocations.json")?;

    if let Some(margin) = if_within
        && !renewal::due(&index, &list, now, margin)
    {
        eprintln!(
            "not due: index.json expires at {}, revocations.json at {}",
            index.expires_at.to_rfc3339(),
            list.expires_at.to_rfc3339()
        );
        return Ok(Vec::new());
    }

    // Check the key before anything is written, so a refused key leaves the catalog as it was.
    ensure_listed(layout, &key, &index.catalog_id)?;

    let renewed = match renewal::renew(
        PreviousDocument {
            bytes: &index_bytes,
            document: &index,
        },
        &list,
        key.trust_domain(),
        now,
        validity,
    ) {
        Ok(renewed) => renewed,
        Err(findings) => return Ok(findings),
    };

    write_if_changed(&index_path, &to_canonical_json(&renewed.index)?)?;
    write_if_changed(&list_path, &to_canonical_json(&renewed.revocations)?)?;

    for document in [DocumentArg::Index, DocumentArg::Revocations] {
        sign(layout, document, Some(signing_key_file), None)?;
    }

    eprintln!(
        "renewed {} index sequence {} until {} and revocation list sequence {} until {}",
        renewed.index.trust_domain.as_str(),
        renewed.index.sequence,
        renewed.index.expires_at.to_rfc3339(),
        renewed.revocations.sequence,
        renewed.revocations.expires_at.to_rfc3339()
    );

    Ok(Vec::new())
}

pub(super) fn expiry(
    layout: &Layout,
    margin: TimeDelta,
    now: DateTime<Utc>,
) -> Result<Vec<CatalogError>, CatalogError> {
    let index: Index = from_json(&read(&layout.document(DocumentArg::Index))?, "index.json")?;
    let list: RevocationList = from_json(
        &read(&layout.document(DocumentArg::Revocations))?,
        "revocations.json",
    )?;

    Ok(renewal::expiring(&index, &list, now, margin))
}

//! Renewal of a signed catalog whose content has not changed.
//!
//! The revocation list lives 7 days and the index 30, so both must be stamped again before they
//! expire even when no release changes. [`renew`] gives the next pair with new sequences and a
//! new validity period; [`expiring`] reports a document that expires within a margin, so a
//! scheduled job fails days before clients would refuse the catalog.

use chrono::{DateTime, TimeDelta, Utc};

use crate::digest::Sha256Hex;
use crate::error::{CatalogError, TrustFailure};
use crate::model::{Index, RevocationList, SCHEMA_VERSION, TrustDomain};
use crate::publish::{PreviousDocument, Validity};
use crate::verify::{check_history, check_index_structure, check_revocations_against_index};

/// Renewed index and revocation list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Renewed {
    /// Next index: same packages, sequence + 1, chained to the previous bytes.
    pub index: Index,
    /// Next revocation list: same entries, sequence + 1.
    pub revocations: RevocationList,
}

/// Stamps both documents again with `now` and `validity`.
///
/// `trust_domain` moves a `test` catalog to `production` or `staging` once, when the first
/// production key signs it. Any other change of domain is refused, as is a list that disagrees
/// with the index.
pub fn renew(
    index: PreviousDocument<'_, Index>,
    revocations: &RevocationList,
    trust_domain: TrustDomain,
    now: DateTime<Utc>,
    validity: Validity,
) -> Result<Renewed, Vec<CatalogError>> {
    let current = index.document.trust_domain;
    if trust_domain != current && current != TrustDomain::Test {
        return Err(vec![CatalogError::TrustFailed(TrustFailure::WrongDomain {
            found: trust_domain.as_str().to_owned(),
        })]);
    }
    if trust_domain == TrustDomain::Test && current != TrustDomain::Test {
        return Err(vec![CatalogError::TrustFailed(TrustFailure::WrongDomain {
            found: TrustDomain::Test.as_str().to_owned(),
        })]);
    }

    let next_index = Index {
        schema_version: SCHEMA_VERSION,
        catalog_id: index.document.catalog_id.clone(),
        trust_domain,
        sequence: index.document.sequence + 1,
        generated_at: now,
        expires_at: now + validity.index,
        previous_sha256: Some(Sha256Hex::digest(index.bytes)),
        packages: index.document.packages.clone(),
    };

    let next_list = RevocationList {
        schema_version: SCHEMA_VERSION,
        catalog_id: revocations.catalog_id.clone(),
        trust_domain,
        sequence: revocations.sequence + 1,
        generated_at: now,
        expires_at: now + validity.revocations,
        entries: revocations.entries.clone(),
    };

    let mut findings = check_index_structure(&next_index);
    findings.extend(check_history(index.document, &next_index));
    findings.extend(check_revocations_against_index(&next_list, &next_index));

    if findings.is_empty() {
        Ok(Renewed {
            index: next_index,
            revocations: next_list,
        })
    } else {
        Err(findings)
    }
}

/// True when either document expires before `now + margin`.
pub fn due(
    index: &Index,
    revocations: &RevocationList,
    now: DateTime<Utc>,
    margin: TimeDelta,
) -> bool {
    let limit = now + margin;
    index.expires_at <= limit || revocations.expires_at <= limit
}

/// One finding per document that expires before `now + margin`.
pub fn expiring(
    index: &Index,
    revocations: &RevocationList,
    now: DateTime<Utc>,
    margin: TimeDelta,
) -> Vec<CatalogError> {
    let limit = now + margin;
    [
        ("index.json", index.expires_at),
        ("revocations.json", revocations.expires_at),
    ]
    .into_iter()
    .filter(|(_, expires_at)| *expires_at <= limit)
    .map(|(name, expires_at)| {
        CatalogError::TrustFailed(TrustFailure::Expired(format!(
            "{} for {name}: renewal is due {} days ahead",
            expires_at.to_rfc3339(),
            margin.num_days()
        )))
    })
    .collect()
}

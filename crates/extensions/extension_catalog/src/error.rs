//! Error classes of the catalog. One class per exit code of the curator CLI.

use thiserror::Error;

/// A failed catalog check. The variant is the class; the text names the item and the rule.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CatalogError {
    /// I/O error or a bug.
    #[error("internal: {0}")]
    Internal(String),
    /// Bad command-line arguments.
    #[error("usage: {0}")]
    Usage(String),
    /// A document fails its schema or a structural rule.
    #[error("schema_invalid: {0}")]
    SchemaInvalid(String),
    /// A digest, size, file list or placeholder check failed.
    #[error("integrity_failed: {0}")]
    IntegrityFailed(String),
    /// An existing `(id, version)` would change, or a release would disappear.
    #[error("immutability_violation: {0}")]
    ImmutabilityViolation(String),
    /// Signature, key, trust domain, sequence, hash chain or expiry check failed.
    #[error("trust_failed: {0}")]
    TrustFailed(TrustFailure),
    /// An archive entry escapes, links, or exceeds a limit.
    #[error("archive_unsafe: {0}")]
    ArchiveUnsafe(String),
    /// ID, version, publisher or dependency substitution.
    #[error("identity_conflict: {0}")]
    IdentityConflict(String),
    /// Revocation of an unknown release, or an attempt to undo one.
    #[error("revocation_conflict: {0}")]
    RevocationConflict(String),
    /// A committed generated file differs from what the sources give.
    #[error("generated_stale: {0}")]
    GeneratedStale(String),
}

/// The reason a trust check failed.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TrustFailure {
    /// The document is larger than the cap read before parsing.
    #[error("document larger than {limit} bytes")]
    DocumentTooLarge {
        /// The cap in bytes.
        limit: usize,
    },
    /// The SHA-256 of the document bytes differs from `signedSha256`.
    #[error("document bytes do not match signedSha256")]
    BodyMismatch,
    /// No signature verified with a known key.
    #[error("signature does not verify")]
    BadSignature,
    /// No signature names a key of this build's trust roots.
    #[error("no signature by a known key")]
    UnknownKey,
    /// The only matching key is revoked.
    #[error("signing key is revoked")]
    KeyRevoked,
    /// The only matching key is outside `notBefore`..`notAfter`.
    #[error("signing key is outside its validity period")]
    KeyOutsideValidity,
    /// The document's trust domain is not one this build accepts.
    #[error("trust domain {found} is not accepted")]
    WrongDomain {
        /// The domain named by the document or key.
        found: String,
    },
    /// The envelope context is not the one expected for this document.
    #[error("signature context {found} where {expected} is required")]
    WrongContext {
        /// The context in the envelope.
        found: String,
        /// The context the verifier requires.
        expected: String,
    },
    /// Envelope and document disagree on domain, catalog or sequence.
    #[error("envelope and document disagree on {0}")]
    EnvelopeMismatch(String),
    /// The sequence is lower than the highest one verified.
    #[error("sequence {found} is lower than {minimum}")]
    SequenceRollback {
        /// Sequence of the presented document.
        found: u64,
        /// Lowest acceptable sequence.
        minimum: u64,
    },
    /// `previousSha256` does not name the stored previous index.
    #[error("previousSha256 does not match the previous index")]
    BrokenChain,
    /// The document is past `expiresAt`.
    #[error("document expired at {0}")]
    Expired(String),
    /// The signing key file lies inside the repository.
    #[error("signing key file is inside the repository")]
    KeyInsideRepository,
    /// The envelope holds no signature.
    #[error("envelope holds no signature")]
    NoSignature,
}

impl CatalogError {
    /// Stable finding code, used in CLI output and tests.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Internal(_) => "internal",
            Self::Usage(_) => "usage",
            Self::SchemaInvalid(_) => "schema_invalid",
            Self::IntegrityFailed(_) => "integrity_failed",
            Self::ImmutabilityViolation(_) => "immutability_violation",
            Self::TrustFailed(_) => "trust_failed",
            Self::ArchiveUnsafe(_) => "archive_unsafe",
            Self::IdentityConflict(_) => "identity_conflict",
            Self::RevocationConflict(_) => "revocation_conflict",
            Self::GeneratedStale(_) => "generated_stale",
        }
    }

    /// Exit code of the curator CLI for this class (`curator-cli.md`, table "Exit codes").
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::Internal(_) => 1,
            Self::Usage(_) => 2,
            Self::SchemaInvalid(_) => 10,
            Self::IntegrityFailed(_) => 13,
            Self::ImmutabilityViolation(_) => 17,
            Self::TrustFailed(_) => 18,
            Self::ArchiveUnsafe(_) => 19,
            Self::IdentityConflict(_) => 20,
            Self::RevocationConflict(_) => 21,
            Self::GeneratedStale(_) => 22,
        }
    }
}

/// Shorthand for a trust failure.
pub(crate) fn trust(reason: TrustFailure) -> CatalogError {
    CatalogError::TrustFailed(reason)
}

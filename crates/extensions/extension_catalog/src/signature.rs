//! Ed25519 signatures with domain separation.
//!
//! The signed message is five lines joined with LF: the context (`rox-extension-index/v1` or
//! `rox-extension-revocations/v1`), the trust domain, the catalog ID, the sequence and the
//! SHA-256 of the document bytes. A revocation-list signature therefore cannot pass as an index
//! signature, a `test` signature cannot pass as a `production` one, and a signature of one
//! sequence cannot be moved to another.
//!
//! Private keys never enter the repository. A test build calls
//! [`CatalogSigningKey::generate_test`] and embeds the public half in that one build.

use std::path::{Path, PathBuf};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use chrono::{DateTime, Utc};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::canonical::{from_json, to_canonical_json};
use crate::digest::Sha256Hex;
use crate::error::{CatalogError, TrustFailure, trust};
use crate::model::{
    KeyStatus, SCHEMA_VERSION, SignatureAlgorithm, SignatureContext, SignatureEntry,
    SignatureEnvelope, TrustDomain, TrustRoot, TrustRoots,
};

/// The exact bytes an Ed25519 signature covers.
pub fn signed_message(
    context: SignatureContext,
    trust_domain: TrustDomain,
    catalog_id: &str,
    sequence: u64,
    signed_sha256: &Sha256Hex,
) -> Vec<u8> {
    format!(
        "{}\n{}\n{}\n{}\n{}",
        context.as_str(),
        trust_domain.as_str(),
        catalog_id,
        sequence,
        signed_sha256
    )
    .into_bytes()
}

/// First 16 hex digits of the SHA-256 of the raw public key.
pub fn key_id(public_key: &VerifyingKey) -> String {
    let digest = hex::encode(Sha256::digest(public_key.to_bytes()));
    digest[..16].to_owned()
}

/// A signing key bound to one trust domain.
pub struct CatalogSigningKey {
    key: SigningKey,
    trust_domain: TrustDomain,
}

/// On-disk form of a signing key. It lives outside the repository only.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SigningKeyFile {
    schema_version: u32,
    trust_domain: TrustDomain,
    /// Base64 of the 32-byte Ed25519 seed.
    secret_key: String,
}

impl CatalogSigningKey {
    /// A fresh key in domain `test`, for one build or one test run.
    pub fn generate_test() -> Self {
        Self::generate(TrustDomain::Test)
    }

    /// A fresh key in `trust_domain`. A `production` or `staging` key is created once with
    /// `cargo x extensions keygen`; its file goes to the secret store, never the repository.
    pub fn generate(trust_domain: TrustDomain) -> Self {
        let mut seed = [0u8; 32];
        rand::rng().fill_bytes(&mut seed);

        Self {
            key: SigningKey::from_bytes(&seed),
            trust_domain,
        }
    }

    /// Reads a key file. Refuses a file inside `repository_root`.
    pub fn read_key_file(path: &Path, repository_root: &Path) -> Result<Self, CatalogError> {
        ensure_outside_repository(path, repository_root)?;

        let bytes = std::fs::read(path)
            .map_err(|err| CatalogError::Internal(format!("{}: {err}", path.display())))?;
        let file: SigningKeyFile = from_json(&bytes, "signing key file")?;
        let seed: [u8; 32] = STANDARD
            .decode(file.secret_key)
            .ok()
            .and_then(|raw| raw.try_into().ok())
            .ok_or_else(|| {
                CatalogError::SchemaInvalid(
                    "signing key file: secretKey is not 32 base64 bytes".to_owned(),
                )
            })?;

        Ok(Self {
            key: SigningKey::from_bytes(&seed),
            trust_domain: file.trust_domain,
        })
    }

    /// Writes the key file. Refuses a path inside `repository_root`.
    pub fn write_key_file(&self, path: &Path, repository_root: &Path) -> Result<(), CatalogError> {
        let parent = path.parent().unwrap_or(path);
        ensure_outside_repository(parent, repository_root)?;

        let file = SigningKeyFile {
            schema_version: SCHEMA_VERSION,
            trust_domain: self.trust_domain,
            secret_key: STANDARD.encode(self.key.to_bytes()),
        };
        let bytes = to_canonical_json(&file)?;

        write_private(path, &bytes)
            .map_err(|err| CatalogError::Internal(format!("{}: {err}", path.display())))
    }

    /// Domain of this key.
    pub fn trust_domain(&self) -> TrustDomain {
        self.trust_domain
    }

    /// Key ID of the public half.
    pub fn key_id(&self) -> String {
        key_id(&self.key.verifying_key())
    }

    /// Trust root for the public half, for `roots.json` or for embedding in a test build.
    pub fn trust_root(&self, catalog_id: &str, not_before: DateTime<Utc>) -> TrustRoot {
        TrustRoot {
            key_id: self.key_id(),
            algorithm: SignatureAlgorithm::Ed25519,
            public_key: STANDARD.encode(self.key.verifying_key().to_bytes()),
            catalog_id: catalog_id.to_owned(),
            trust_domain: self.trust_domain,
            status: KeyStatus::Active,
            not_before,
            not_after: None,
        }
    }

    /// Signs one document and returns its envelope.
    pub fn sign(
        &self,
        context: SignatureContext,
        catalog_id: &str,
        sequence: u64,
        document: &[u8],
    ) -> SignatureEnvelope {
        let signed_sha256 = Sha256Hex::digest(document);
        let message = signed_message(
            context,
            self.trust_domain,
            catalog_id,
            sequence,
            &signed_sha256,
        );
        let signature = self.key.sign(&message);

        SignatureEnvelope {
            schema_version: SCHEMA_VERSION,
            context,
            trust_domain: self.trust_domain,
            catalog_id: catalog_id.to_owned(),
            sequence,
            signed_sha256,
            signatures: vec![SignatureEntry {
                key_id: self.key_id(),
                algorithm: SignatureAlgorithm::Ed25519,
                signature: STANDARD.encode(signature.to_bytes()),
            }],
        }
    }
}

// Writes the key file readable by its owner only.
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write as _;

    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    options.open(path)?.write_all(bytes)
}

/// Refuses a key path inside the repository, so a key is never written or read where `git add`
/// could pick it up.
pub fn ensure_outside_repository(path: &Path, repository_root: &Path) -> Result<(), CatalogError> {
    let path = resolve_path(path)?;
    let root = resolve_path(repository_root)?;

    if path.starts_with(&root) {
        Err(trust(TrustFailure::KeyInsideRepository))
    } else {
        Ok(())
    }
}

// Resolves links in the longest existing ancestor and appends the rest, so a file that does not
// exist yet resolves the same way as its directory (on macOS `/var` is a link to `/private/var`).
fn resolve_path(path: &Path) -> Result<PathBuf, CatalogError> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|err| CatalogError::Internal(format!("current directory: {err}")))?
            .join(path)
    };

    let mut existing = absolute.as_path();
    let mut missing_tail = Vec::new();

    loop {
        if let Ok(resolved) = std::fs::canonicalize(existing) {
            let mut full = resolved;
            for name in missing_tail.iter().rev() {
                full.push(name);
            }
            return Ok(full);
        }

        match (existing.parent(), existing.file_name()) {
            (Some(parent), Some(name)) => {
                missing_tail.push(name.to_owned());
                existing = parent;
            }
            _ => {
                return Err(CatalogError::Usage(format!(
                    "cannot resolve `{}`",
                    path.display()
                )));
            }
        }
    }
}

/// A public key this build trusts, decoded once.
#[derive(Debug, Clone)]
pub struct TrustAnchor {
    root: TrustRoot,
    key: VerifyingKey,
}

impl TrustAnchor {
    /// Decodes one root. The key ID must match the public key.
    pub fn from_root(root: TrustRoot) -> Result<Self, CatalogError> {
        let raw: [u8; 32] = STANDARD
            .decode(&root.public_key)
            .ok()
            .and_then(|raw| raw.try_into().ok())
            .ok_or_else(|| {
                CatalogError::SchemaInvalid(format!(
                    "trust root {}: publicKey is not 32 base64 bytes",
                    root.key_id
                ))
            })?;
        let key = VerifyingKey::from_bytes(&raw).map_err(|_| {
            CatalogError::SchemaInvalid(format!("trust root {}: not an Ed25519 key", root.key_id))
        })?;

        if key_id(&key) != root.key_id {
            return Err(CatalogError::SchemaInvalid(format!(
                "trust root {}: keyId does not match the public key",
                root.key_id
            )));
        }

        Ok(Self { root, key })
    }

    /// Decodes `roots.json`. A `test` key in it is refused: test keys exist only in one build.
    pub fn from_roots_file(roots: TrustRoots) -> Result<Vec<Self>, CatalogError> {
        if roots.schema_version != SCHEMA_VERSION {
            return Err(CatalogError::SchemaInvalid(
                "roots.json: schemaVersion must be 1".to_owned(),
            ));
        }

        roots
            .keys
            .into_iter()
            .map(|root| {
                if root.trust_domain == TrustDomain::Test {
                    return Err(CatalogError::SchemaInvalid(format!(
                        "roots.json holds test key {}; test keys are generated per build",
                        root.key_id
                    )));
                }
                Self::from_root(root)
            })
            .collect()
    }

    /// The decoded root.
    pub fn root(&self) -> &TrustRoot {
        &self.root
    }
}

/// Verifies a detached envelope over `document`.
///
/// Order: context, accepted domain, body digest, then at least one signature by a usable key of
/// the same catalog and domain. The envelope's catalog and sequence are compared with the
/// document by the caller after it parses the document.
pub fn verify_envelope(
    document: &[u8],
    envelope: &SignatureEnvelope,
    expected_context: SignatureContext,
    anchors: &[TrustAnchor],
    accepted_domains: &[TrustDomain],
    now: DateTime<Utc>,
) -> Result<(), CatalogError> {
    if envelope.schema_version != SCHEMA_VERSION {
        return Err(CatalogError::SchemaInvalid(
            "signature envelope: schemaVersion must be 1".to_owned(),
        ));
    }

    if envelope.context != expected_context {
        return Err(trust(TrustFailure::WrongContext {
            found: envelope.context.as_str().to_owned(),
            expected: expected_context.as_str().to_owned(),
        }));
    }

    if !accepted_domains.contains(&envelope.trust_domain) {
        return Err(trust(TrustFailure::WrongDomain {
            found: envelope.trust_domain.as_str().to_owned(),
        }));
    }

    if Sha256Hex::digest(document) != envelope.signed_sha256 {
        return Err(trust(TrustFailure::BodyMismatch));
    }

    if envelope.signatures.is_empty() {
        return Err(trust(TrustFailure::NoSignature));
    }

    if envelope.signatures.len() > 4 {
        return Err(CatalogError::SchemaInvalid(
            "signature envelope: more than 4 signatures".to_owned(),
        ));
    }

    let message = signed_message(
        envelope.context,
        envelope.trust_domain,
        &envelope.catalog_id,
        envelope.sequence,
        &envelope.signed_sha256,
    );

    // Report the most specific failure when no signature verifies: a bad signature by a usable
    // key beats a revoked or expired key, which beats an unknown key.
    let mut failure = TrustFailure::UnknownKey;

    for entry in &envelope.signatures {
        let matching = anchors.iter().filter(|anchor| {
            anchor.root.key_id == entry.key_id
                && anchor.root.catalog_id == envelope.catalog_id
                && anchor.root.trust_domain == envelope.trust_domain
        });

        for anchor in matching {
            if anchor.root.status == KeyStatus::Revoked {
                failure = more_specific(failure, TrustFailure::KeyRevoked);
                continue;
            }

            let expired = anchor.root.not_after.is_some_and(|end| now >= end);
            if now < anchor.root.not_before || expired {
                failure = more_specific(failure, TrustFailure::KeyOutsideValidity);
                continue;
            }

            let signature = STANDARD
                .decode(&entry.signature)
                .ok()
                .and_then(|raw| <[u8; 64]>::try_from(raw).ok())
                .map(|raw| Signature::from_bytes(&raw));

            match signature {
                Some(signature) if anchor.key.verify_strict(&message, &signature).is_ok() => {
                    return Ok(());
                }
                _ => failure = TrustFailure::BadSignature,
            }
        }
    }

    Err(trust(failure))
}

fn more_specific(current: TrustFailure, candidate: TrustFailure) -> TrustFailure {
    match current {
        TrustFailure::BadSignature => current,
        _ => candidate,
    }
}

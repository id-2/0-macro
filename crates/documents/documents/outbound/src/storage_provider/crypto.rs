//! Envelope AES-256-GCM encryption for Rox object storage (RX-10).
//!
//! Each storage owner (`account` or `team`) has its own Key Encryption Key (KEK)
//! stored strictly outside Google Drive in [`OwnerKeyRing`], wrapped under a
//! server-side [`MasterKey`]. Every encrypted object receives a fresh random
//! 256-bit Data Encryption Key (DEK) and fresh 96-bit GCM nonces, bound via AAD
//! to `(owner_kind, owner_id, key_id, object_id, version_id)`.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use aes_gcm::aead::{Aead, Payload};
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
use hmac::{Hmac, Mac};
use rand::RngCore;
use sha2::{Digest, Sha256};

type HmacSha256 = Hmac<Sha256>;
use thiserror::Error;
use user_quota::storage_quota::StorageOwner;
use zeroize::Zeroizing;

/// Magic header identifying a Rox envelope-encrypted blob.
pub const ENVELOPE_MAGIC: &[u8; 4] = b"ROXE";

/// Current envelope wire-format version.
pub const ENVELOPE_VERSION: u8 = 1;

/// AES-256 key length in bytes.
pub const AES_KEY_LEN: usize = 32;

/// AES-GCM 96-bit nonce length in bytes.
pub const GCM_NONCE_LEN: usize = 12;

/// AES-GCM authentication tag length in bytes.
pub const GCM_TAG_LEN: usize = 16;

/// Length of an AES-256-GCM wrapped 32-byte DEK (`32 + 16`).
pub const WRAPPED_DEK_LEN: usize = AES_KEY_LEN + GCM_TAG_LEN;

/// Exact byte overhead added by the envelope header, nonces, wrapped DEK, and GCM tag.
///
/// Layout: `magic(4) || version(1) || wrap_nonce(12) || wrapped_dek(48) || payload_nonce(12) || tag(16) = 93`.
pub const ENVELOPE_OVERHEAD_BYTES: usize =
    ENVELOPE_MAGIC.len() + 1 + GCM_NONCE_LEN + WRAPPED_DEK_LEN + GCM_NONCE_LEN + GCM_TAG_LEN;

/// Which SHA-256 digest failed verification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DigestKind {
    /// Digest over unencrypted object bytes.
    Plaintext,
    /// Digest over the full envelope-encrypted blob.
    Ciphertext,
}

/// Errors returned by envelope encryption, key management, and SHA-256 verification.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum CryptoError {
    /// Hex-encoded key material did not decode to exactly 32 bytes.
    #[error("invalid master key length or encoding")]
    InvalidMasterKey,
    /// Requested owner key does not exist in the server-side key ring.
    #[error("owner key not found for {owner:?} with key_id `{key_id}`")]
    KeyNotFound {
        /// Owner whose key was requested.
        owner: StorageOwner,
        /// Missing key identifier.
        key_id: String,
    },
    /// Envelope blob was truncated or had an unknown header/version.
    #[error("malformed encrypted envelope: {0}")]
    MalformedEnvelope(String),
    /// AES-256-GCM encryption failed.
    #[error("envelope encryption failed")]
    EncryptFailed,
    /// AES-256-GCM authentication or decryption failed (wrong key, tampered bytes, or AAD mismatch).
    #[error("envelope decryption or authentication failed")]
    DecryptFailed,
    /// Computed SHA-256 digest did not match the expected digest.
    #[error("{kind:?} sha256 mismatch: expected {expected}, actual {actual}")]
    IntegrityMismatch {
        /// Whether plaintext or ciphertext failed verification.
        kind: DigestKind,
        /// Expected lowercase hex SHA-256 digest.
        expected: String,
        /// Observed lowercase hex SHA-256 digest.
        actual: String,
    },
    /// Object size exceeded `i64::MAX`.
    #[error("object size overflows i64")]
    SizeOverflow,
}

/// Computes lowercase hex-encoded SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

/// Verifies `bytes` against an expected hex-encoded SHA-256 digest using constant-time byte folding.
pub fn verify_sha256_hex(
    bytes: &[u8],
    expected_hex: &str,
    kind: DigestKind,
) -> Result<(), CryptoError> {
    let actual = sha256_hex(bytes);
    let expected = expected_hex.trim().to_ascii_lowercase();
    if constant_time_eq_bytes(actual.as_bytes(), expected.as_bytes()) {
        Ok(())
    } else {
        Err(CryptoError::IntegrityMismatch {
            kind,
            expected,
            actual,
        })
    }
}

fn constant_time_eq_bytes(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&left, &right) in a.iter().zip(b.iter()) {
        diff |= left ^ right;
    }
    diff == 0
}

/// Server-side master wrapping key kept strictly outside Google Drive.
///
/// Zeroized on drop and redacted in `Debug` output.
pub struct MasterKey(Zeroizing<[u8; AES_KEY_LEN]>);

impl MasterKey {
    /// Wraps raw 32-byte master key material.
    pub fn from_bytes(bytes: [u8; AES_KEY_LEN]) -> Self {
        Self(Zeroizing::new(bytes))
    }

    /// Generates a fresh cryptographically random 256-bit master key.
    pub fn generate_random() -> Self {
        let mut key = Zeroizing::new([0u8; AES_KEY_LEN]);
        rand::rng().fill_bytes(&mut *key);
        Self(key)
    }

    /// Decodes a 64-character hex string into a [`MasterKey`].
    pub fn from_hex(hex_str: &str) -> Result<Self, CryptoError> {
        let decoded =
            Zeroizing::new(hex::decode(hex_str.trim()).map_err(|_| CryptoError::InvalidMasterKey)?);
        let bytes: [u8; AES_KEY_LEN] = decoded
            .as_slice()
            .try_into()
            .map_err(|_| CryptoError::InvalidMasterKey)?;
        Ok(Self::from_bytes(bytes))
    }

    fn cipher(&self) -> Aes256Gcm {
        Aes256Gcm::new(self.0.as_ref().into())
    }
}

impl std::fmt::Debug for MasterKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MasterKey(<redacted>)")
    }
}

#[derive(Clone, Debug)]
struct WrappedOwnerKek {
    nonce: [u8; GCM_NONCE_LEN],
    ciphertext: Vec<u8>,
}

#[derive(Debug, Default)]
struct KeyRingState {
    active_version: HashMap<StorageOwner, u32>,
    wrapped_keks: HashMap<(StorageOwner, String), WrappedOwnerKek>,
}

/// Server-side owner-isolated key ring kept strictly outside Google Drive.
///
/// Each `(owner_kind, owner_id, key_id)` maps to an independent 256-bit KEK
/// wrapped under [`MasterKey`] with owner-bound AAD.
pub struct OwnerKeyRing {
    master_key: MasterKey,
    state: RwLock<KeyRingState>,
}

impl std::fmt::Debug for OwnerKeyRing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OwnerKeyRing")
            .field("master_key", &self.master_key)
            .finish_non_exhaustive()
    }
}

impl OwnerKeyRing {
    /// Creates an owner key ring protected by the given server-side [`MasterKey`].
    pub fn new(master_key: MasterKey) -> Self {
        Self {
            master_key,
            state: RwLock::new(KeyRingState::default()),
        }
    }

    /// Creates an ephemeral key ring backed by a newly generated random master key.
    pub fn new_ephemeral() -> Self {
        Self::new(MasterKey::generate_random())
    }

    /// Returns the owner's active `key_id`, provisioning an owner-isolated KEK if absent.
    pub fn ensure_owner_key(&self, owner: StorageOwner) -> Result<String, CryptoError> {
        {
            let guard = self
                .state
                .read()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some(&version) = guard.active_version.get(&owner) {
                return Ok(format_owner_key_id(owner, version));
            }
        }
        self.provision_next_version(owner)
    }

    /// Rotates the owner's active KEK to a new version while retaining older versions for reads.
    pub fn rotate_owner_key(&self, owner: StorageOwner) -> Result<String, CryptoError> {
        self.provision_next_version(owner)
    }

    /// Lists all `key_id` values provisioned for `owner`.
    pub fn owner_key_ids(&self, owner: StorageOwner) -> Vec<String> {
        let guard = self
            .state
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut ids: Vec<String> = guard
            .wrapped_keks
            .keys()
            .filter(|(k_owner, _)| *k_owner == owner)
            .map(|(_, key_id)| key_id.clone())
            .collect();
        ids.sort();
        ids
    }

    fn provision_next_version(&self, owner: StorageOwner) -> Result<String, CryptoError> {
        let mut guard = self
            .state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let next_version = guard
            .active_version
            .get(&owner)
            .copied()
            .unwrap_or(0)
            .saturating_add(1);
        let key_id = format_owner_key_id(owner, next_version);

        let kek = self.derive_owner_kek(owner, &key_id)?;

        let mut nonce = [0u8; GCM_NONCE_LEN];
        rand::rng().fill_bytes(&mut nonce);

        let aad = owner_kek_aad(owner, &key_id);
        let ciphertext = self
            .master_key
            .cipher()
            .encrypt(
                &Nonce::from(nonce),
                Payload {
                    msg: kek.as_slice(),
                    aad: &aad,
                },
            )
            .map_err(|_| CryptoError::EncryptFailed)?;

        guard.wrapped_keks.insert(
            (owner, key_id.clone()),
            WrappedOwnerKek { nonce, ciphertext },
        );
        guard.active_version.insert(owner, next_version);
        Ok(key_id)
    }

    fn derive_owner_kek(
        &self,
        owner: StorageOwner,
        key_id: &str,
    ) -> Result<Zeroizing<[u8; AES_KEY_LEN]>, CryptoError> {
        let mut mac = <HmacSha256 as Mac>::new_from_slice(self.master_key.0.as_ref())
            .map_err(|_| CryptoError::InvalidMasterKey)?;
        mac.update(&owner_kek_aad(owner, key_id));
        let tag = mac.finalize().into_bytes();
        let bytes: [u8; AES_KEY_LEN] = tag.into();
        Ok(Zeroizing::new(bytes))
    }

    fn unwrap_owner_kek(
        &self,
        owner: StorageOwner,
        key_id: &str,
    ) -> Result<Zeroizing<[u8; AES_KEY_LEN]>, CryptoError> {
        let wrapped = {
            let guard = self
                .state
                .read()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            guard.wrapped_keks.get(&(owner, key_id.to_owned())).cloned()
        };

        let Some(wrapped) = wrapped else {
            // Cross-process / post-restart deterministic KDF recovery:
            // Only accepts a well-formed `kek:<owner_kind>:<owner_id>:v<n>` belonging
            // strictly to `owner`, preserving cross-owner cryptographic isolation.
            if !is_valid_owner_key_id(owner, key_id) {
                return Err(CryptoError::KeyNotFound {
                    owner,
                    key_id: key_id.to_owned(),
                });
            }
            return self.derive_owner_kek(owner, key_id);
        };

        let aad = owner_kek_aad(owner, key_id);
        let plaintext = Zeroizing::new(
            self.master_key
                .cipher()
                .decrypt(
                    &Nonce::from(wrapped.nonce),
                    Payload {
                        msg: &wrapped.ciphertext,
                        aad: &aad,
                    },
                )
                .map_err(|_| CryptoError::DecryptFailed)?,
        );
        let key_bytes: [u8; AES_KEY_LEN] = plaintext
            .as_slice()
            .try_into()
            .map_err(|_| CryptoError::DecryptFailed)?;
        Ok(Zeroizing::new(key_bytes))
    }
}

/// Envelope-encrypted payload and dual integrity digests produced by [`EnvelopeCipher::encrypt`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EncryptedEnvelope {
    /// Owner-scoped KEK identifier stored in `storage_object_providers.key_id`.
    pub key_id: String,
    /// Original plaintext size in bytes (`storage_object_providers.size_bytes`).
    pub plaintext_size_bytes: i64,
    /// Total ciphertext envelope size in bytes (used for physical pool capacity).
    pub ciphertext_size_bytes: i64,
    /// Exact encryption framing overhead (`ciphertext_size_bytes - plaintext_size_bytes`).
    pub encryption_overhead_bytes: i64,
    /// Lowercase hex SHA-256 of the plaintext bytes.
    pub plaintext_sha256: String,
    /// Lowercase hex SHA-256 of the ciphertext envelope bytes.
    pub ciphertext_sha256: String,
    /// Complete opaque encrypted blob uploaded to Google Drive.
    pub ciphertext: Vec<u8>,
}

/// Envelope AES-256-GCM cipher binding every object to its owner, key ID, object ID, and version ID.
#[derive(Clone, Debug)]
pub struct EnvelopeCipher {
    key_ring: Arc<OwnerKeyRing>,
}

impl EnvelopeCipher {
    /// Creates an [`EnvelopeCipher`] backed by the given server-side [`OwnerKeyRing`].
    pub fn new(key_ring: Arc<OwnerKeyRing>) -> Self {
        Self { key_ring }
    }

    /// Returns the underlying server-side [`OwnerKeyRing`].
    pub fn key_ring(&self) -> &Arc<OwnerKeyRing> {
        &self.key_ring
    }

    /// Encrypts `plaintext` with a fresh random DEK wrapped under `owner`'s isolated KEK.
    pub fn encrypt(
        &self,
        owner: StorageOwner,
        object_id: &str,
        version_id: &str,
        plaintext: &[u8],
    ) -> Result<EncryptedEnvelope, CryptoError> {
        let key_id = self.key_ring.ensure_owner_key(owner)?;
        let owner_kek = self.key_ring.unwrap_owner_kek(owner, &key_id)?;

        let mut dek = Zeroizing::new([0u8; AES_KEY_LEN]);
        rand::rng().fill_bytes(&mut *dek);

        let mut wrap_nonce = [0u8; GCM_NONCE_LEN];
        rand::rng().fill_bytes(&mut wrap_nonce);

        let dek_aad = wrapped_dek_aad(owner, &key_id);
        let wrapped_dek = Aes256Gcm::new(owner_kek.as_ref().into())
            .encrypt(
                &Nonce::from(wrap_nonce),
                Payload {
                    msg: dek.as_slice(),
                    aad: &dek_aad,
                },
            )
            .map_err(|_| CryptoError::EncryptFailed)?;

        let mut payload_nonce = [0u8; GCM_NONCE_LEN];
        rand::rng().fill_bytes(&mut payload_nonce);

        let obj_aad = object_payload_aad(owner, &key_id, object_id, version_id);
        let encrypted_body = Aes256Gcm::new(dek.as_ref().into())
            .encrypt(
                &Nonce::from(payload_nonce),
                Payload {
                    msg: plaintext,
                    aad: &obj_aad,
                },
            )
            .map_err(|_| CryptoError::EncryptFailed)?;

        let mut ciphertext = Vec::with_capacity(plaintext.len() + ENVELOPE_OVERHEAD_BYTES);
        ciphertext.extend_from_slice(ENVELOPE_MAGIC);
        ciphertext.push(ENVELOPE_VERSION);
        ciphertext.extend_from_slice(&wrap_nonce);
        ciphertext.extend_from_slice(&wrapped_dek);
        ciphertext.extend_from_slice(&payload_nonce);
        ciphertext.extend_from_slice(&encrypted_body);

        let plaintext_size_bytes =
            i64::try_from(plaintext.len()).map_err(|_| CryptoError::SizeOverflow)?;
        let ciphertext_size_bytes =
            i64::try_from(ciphertext.len()).map_err(|_| CryptoError::SizeOverflow)?;
        let encryption_overhead_bytes = ciphertext_size_bytes
            .checked_sub(plaintext_size_bytes)
            .ok_or(CryptoError::SizeOverflow)?;

        Ok(EncryptedEnvelope {
            key_id,
            plaintext_size_bytes,
            ciphertext_size_bytes,
            encryption_overhead_bytes,
            plaintext_sha256: sha256_hex(plaintext),
            ciphertext_sha256: sha256_hex(&ciphertext),
            ciphertext,
        })
    }

    /// Verifies ciphertext SHA-256, decrypts the envelope, and verifies plaintext SHA-256.
    #[allow(clippy::too_many_arguments)]
    pub fn decrypt(
        &self,
        owner: StorageOwner,
        key_id: &str,
        object_id: &str,
        version_id: &str,
        ciphertext: &[u8],
        expected_ciphertext_sha256: Option<&str>,
        expected_plaintext_sha256: Option<&str>,
    ) -> Result<Vec<u8>, CryptoError> {
        if let Some(expected_ct) = expected_ciphertext_sha256 {
            verify_sha256_hex(ciphertext, expected_ct, DigestKind::Ciphertext)?;
        }

        if ciphertext.len() < ENVELOPE_OVERHEAD_BYTES {
            return Err(CryptoError::MalformedEnvelope(
                "ciphertext shorter than envelope header".to_owned(),
            ));
        }

        let (magic, rest) = ciphertext.split_at(ENVELOPE_MAGIC.len());
        if magic != ENVELOPE_MAGIC {
            return Err(CryptoError::MalformedEnvelope(
                "invalid envelope magic bytes".to_owned(),
            ));
        }

        let (&version, rest) = rest
            .split_first()
            .ok_or_else(|| CryptoError::MalformedEnvelope("missing version byte".to_owned()))?;
        if version != ENVELOPE_VERSION {
            return Err(CryptoError::MalformedEnvelope(format!(
                "unsupported envelope version {version}"
            )));
        }

        let (wrap_nonce_slice, rest) = rest.split_at(GCM_NONCE_LEN);
        let (wrapped_dek, rest) = rest.split_at(WRAPPED_DEK_LEN);
        let (payload_nonce_slice, encrypted_body) = rest.split_at(GCM_NONCE_LEN);

        let wrap_nonce: [u8; GCM_NONCE_LEN] = wrap_nonce_slice
            .try_into()
            .map_err(|_| CryptoError::MalformedEnvelope("invalid wrap nonce".to_owned()))?;
        let payload_nonce: [u8; GCM_NONCE_LEN] = payload_nonce_slice
            .try_into()
            .map_err(|_| CryptoError::MalformedEnvelope("invalid payload nonce".to_owned()))?;

        let owner_kek = self.key_ring.unwrap_owner_kek(owner, key_id)?;
        let dek_aad = wrapped_dek_aad(owner, key_id);
        let dek_vec = Zeroizing::new(
            Aes256Gcm::new(owner_kek.as_ref().into())
                .decrypt(
                    &Nonce::from(wrap_nonce),
                    Payload {
                        msg: wrapped_dek,
                        aad: &dek_aad,
                    },
                )
                .map_err(|_| CryptoError::DecryptFailed)?,
        );
        let dek_bytes: [u8; AES_KEY_LEN] = dek_vec
            .as_slice()
            .try_into()
            .map_err(|_| CryptoError::DecryptFailed)?;
        let dek = Zeroizing::new(dek_bytes);

        let obj_aad = object_payload_aad(owner, key_id, object_id, version_id);
        let plaintext = Aes256Gcm::new(dek.as_ref().into())
            .decrypt(
                &Nonce::from(payload_nonce),
                Payload {
                    msg: encrypted_body,
                    aad: &obj_aad,
                },
            )
            .map_err(|_| CryptoError::DecryptFailed)?;

        if let Some(expected_pt) = expected_plaintext_sha256 {
            verify_sha256_hex(&plaintext, expected_pt, DigestKind::Plaintext)?;
        }

        Ok(plaintext)
    }
}

fn format_owner_key_id(owner: StorageOwner, version: u32) -> String {
    format!("kek:{}:{}:v{version}", owner.kind.as_str(), owner.id)
}

fn is_valid_owner_key_id(owner: StorageOwner, key_id: &str) -> bool {
    let prefix = format!("kek:{}:{}:v", owner.kind.as_str(), owner.id);
    let Some(version_str) = key_id.strip_prefix(&prefix) else {
        return false;
    };
    version_str
        .parse::<u32>()
        .is_ok_and(|version| version >= 1 && version_str == version.to_string())
}

fn push_len_prefixed(buf: &mut Vec<u8>, part: &[u8]) {
    let len = u32::try_from(part.len()).unwrap_or(u32::MAX);
    buf.extend_from_slice(&len.to_be_bytes());
    buf.extend_from_slice(part);
}

fn owner_kek_aad(owner: StorageOwner, key_id: &str) -> Vec<u8> {
    let mut aad = Vec::with_capacity(64);
    push_len_prefixed(&mut aad, b"rox-owner-kek-v1");
    push_len_prefixed(&mut aad, owner.kind.as_str().as_bytes());
    push_len_prefixed(&mut aad, owner.id.as_bytes());
    push_len_prefixed(&mut aad, key_id.as_bytes());
    aad
}

fn wrapped_dek_aad(owner: StorageOwner, key_id: &str) -> Vec<u8> {
    let mut aad = Vec::with_capacity(64);
    push_len_prefixed(&mut aad, b"rox-dek-wrap-v1");
    push_len_prefixed(&mut aad, owner.kind.as_str().as_bytes());
    push_len_prefixed(&mut aad, owner.id.as_bytes());
    push_len_prefixed(&mut aad, key_id.as_bytes());
    aad
}

fn object_payload_aad(
    owner: StorageOwner,
    key_id: &str,
    object_id: &str,
    version_id: &str,
) -> Vec<u8> {
    let mut aad = Vec::with_capacity(96);
    push_len_prefixed(&mut aad, b"rox-object-v1");
    push_len_prefixed(&mut aad, owner.kind.as_str().as_bytes());
    push_len_prefixed(&mut aad, owner.id.as_bytes());
    push_len_prefixed(&mut aad, key_id.as_bytes());
    push_len_prefixed(&mut aad, object_id.as_bytes());
    push_len_prefixed(&mut aad, version_id.as_bytes());
    aad
}

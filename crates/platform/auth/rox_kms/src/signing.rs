//! The signing port: ECDSA P-256 over a SHA-256 digest, the key never leaving
//! the KMS.

use crate::aws::AwsKms;
use crate::error::KmsError;
use crate::types::KmsKeyId;

/// The KMS operations token signers need.
///
/// Both answers are DER, whatever the provider sends on the wire.
// `async_trait` keeps the port object-safe, for the `Arc<dyn KmsSigning>` a
// composition root holds once it picks the provider at startup.
#[async_trait::async_trait]
pub trait KmsSigning: Send + Sync {
    /// The public half of `key` (SubjectPublicKeyInfo DER) and the key's bare
    /// id.
    async fn public_key(&self, key: &KmsKeyId) -> Result<(Vec<u8>, String), KmsError>;

    /// The ECDSA_SHA_256 signature of a SHA-256 `digest`, as DER.
    async fn sign_digest(&self, key: &KmsKeyId, digest: &[u8]) -> Result<Vec<u8>, KmsError>;
}

#[async_trait::async_trait]
impl KmsSigning for AwsKms {
    async fn public_key(&self, key: &KmsKeyId) -> Result<(Vec<u8>, String), KmsError> {
        AwsKms::public_key(self, key).await
    }

    async fn sign_digest(&self, key: &KmsKeyId, digest: &[u8]) -> Result<Vec<u8>, KmsError> {
        AwsKms::sign_digest(self, key, digest).await
    }
}

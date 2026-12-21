//! [`Kms`] and [`KmsSigning`] over Scaleway Key Manager (`v1alpha1`).
//!
//! Two differences from AWS KMS:
//!
//! - Scaleway authenticates `associated_data` but has no IAM condition on it
//!   that this crate relies on, so the whole KMS context is encoded into it.
//! - Its `generate-data-key` takes no `associated_data`, so a data key is drawn
//!   here and wrapped with `encrypt`. The key crosses the wire in a request
//!   body: never log or trace bodies. Wiping is best effort: the HTTP client's
//!   own buffers are not zeroized.

#[cfg(test)]
mod test;

use std::collections::BTreeMap;
use std::str::FromStr;
use std::time::Duration;

use aes_gcm::aead::OsRng;
use aes_gcm::aead::rand_core::RngCore;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use reqwest::header::{CONTENT_TYPE, HeaderMap, HeaderValue};
use reqwest::{Method, StatusCode, redirect};
use serde::{Deserialize, Serialize};
use tracing::Span;
use zeroize::Zeroizing;

use crate::aws::record_outcome;
use crate::context::EncryptionContext;
use crate::data_key::{DATA_KEY_LENGTH, DataKey};
use crate::error::KmsError;
use crate::kms::{GeneratedDataKey, Kms};
use crate::secret::Plaintext;
use crate::signing::KmsSigning;
use crate::types::{KmsCiphertext, KmsKeyArn, KmsKeyId};

const API_URL: &str = "https://api.scaleway.com";
const AUTH_HEADER: &str = "x-auth-token";
/// Prefix of the recorded `kms_key_id`: `scw:<region>:<key uuid>`.
const KEY_PREFIX: &str = "scw:";
/// Domain separator of the associated data. Never change it: rows stop opening.
const CONTEXT_DOMAIN: &[u8] = b"rox-kms-context-v1";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
/// Waits before each retry of a throttled or unavailable call.
const RETRY_DELAYS: [Duration; 2] = [Duration::from_millis(100), Duration::from_millis(400)];

/// A Scaleway region that serves Key Manager.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScalewayRegion {
    /// Paris.
    FrPar,
    /// Amsterdam.
    NlAms,
    /// Warsaw.
    PlWaw,
}

impl ScalewayRegion {
    const fn as_str(self) -> &'static str {
        match self {
            Self::FrPar => "fr-par",
            Self::NlAms => "nl-ams",
            Self::PlWaw => "pl-waw",
        }
    }
}

impl FromStr for ScalewayRegion {
    type Err = ScalewayConfigError;

    fn from_str(region: &str) -> Result<Self, Self::Err> {
        [Self::FrPar, Self::NlAms, Self::PlWaw]
            .into_iter()
            .find(|known| known.as_str() == region)
            .ok_or(ScalewayConfigError::UnknownRegion)
    }
}

/// [`ScalewayKms`] could not be built. Never carries the secret.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ScalewayConfigError {
    /// The region serves no Key Manager.
    #[error("unknown Scaleway region")]
    UnknownRegion,
    /// The secret key is blank or cannot be sent as a header.
    #[error("malformed Scaleway secret key")]
    MalformedSecretKey,
    /// The HTTP client could not be built.
    #[error("could not build the Scaleway HTTP client")]
    HttpClient,
}

/// [`Kms`] over Scaleway Key Manager.
#[derive(Clone)]
pub struct ScalewayKms {
    http: reqwest::Client,
    base_url: String,
    region: ScalewayRegion,
    /// Marked sensitive, so it is redacted from `Debug`.
    token: HeaderValue,
}

#[derive(Serialize)]
struct EncryptRequest<'a> {
    plaintext: &'a str,
    associated_data: &'a str,
}

#[derive(Serialize)]
struct DecryptRequest<'a> {
    ciphertext: &'a str,
    associated_data: &'a str,
}

#[derive(Serialize)]
struct SignRequest<'a> {
    digest: &'a str,
}

#[derive(Deserialize)]
struct EncryptResponse {
    key_id: String,
    ciphertext: String,
}

#[derive(Deserialize)]
struct DecryptResponse {
    plaintext: String,
}

#[derive(Deserialize)]
struct SignResponse {
    signature: String,
}

#[derive(Deserialize)]
struct PublicKeyResponse {
    pem: String,
}

impl ScalewayKms {
    /// Calls Key Manager in `region` as the IAM application owning
    /// `secret_key`.
    pub fn new(region: ScalewayRegion, secret_key: &str) -> Result<Self, ScalewayConfigError> {
        Self::at(API_URL, region, secret_key)
    }

    fn at(
        base_url: &str,
        region: ScalewayRegion,
        secret_key: &str,
    ) -> Result<Self, ScalewayConfigError> {
        if secret_key.trim().is_empty() {
            return Err(ScalewayConfigError::MalformedSecretKey);
        }
        let mut token = HeaderValue::from_str(secret_key.trim())
            .map_err(|_| ScalewayConfigError::MalformedSecretKey)?;
        token.set_sensitive(true);
        // A redirect would carry the token to whatever it names.
        let http = reqwest::Client::builder()
            .redirect(redirect::Policy::none())
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .build()
            .map_err(|_| ScalewayConfigError::HttpClient)?;
        Ok(Self {
            http,
            base_url: base_url.to_owned(),
            region,
            token,
        })
    }

    /// The key's UUID from a configured id or a recorded `scw:` one. Anything
    /// else is refused before it can reach the request path.
    fn key_uuid<'a>(&self, key: &'a KmsKeyId) -> Result<&'a str, KmsError> {
        let id = match key.as_str().strip_prefix(KEY_PREFIX) {
            Some(recorded) => recorded
                .split_once(':')
                .filter(|(region, _)| *region == self.region.as_str())
                .map(|(_, id)| id)
                .ok_or(KmsError::refused())?,
            None => key.as_str(),
        };
        let is_uuid = id.len() == 36
            && id.bytes().enumerate().all(|(index, byte)| match index {
                8 | 13 | 18 | 23 => byte == b'-',
                _ => byte.is_ascii_hexdigit(),
            });
        if is_uuid {
            Ok(id)
        } else {
            Err(KmsError::refused())
        }
    }

    /// One Key Manager call, retried while it is throttled or unavailable.
    async fn call(
        &self,
        method: Method,
        key: &KmsKeyId,
        operation: &str,
        body: Option<Zeroizing<Vec<u8>>>,
    ) -> Result<Zeroizing<Vec<u8>>, KmsError> {
        let url = format!(
            "{}/key-manager/v1alpha1/regions/{}/keys/{}/{operation}",
            self.base_url,
            self.region.as_str(),
            self.key_uuid(key)?,
        );
        let mut delays = RETRY_DELAYS.iter();
        let mut failed_status = None;
        loop {
            let mut headers = HeaderMap::new();
            headers.insert(AUTH_HEADER, self.token.clone());
            headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
            rox_tower_layers::inject_trace_headers(&mut headers);
            let mut request = self.http.request(method.clone(), &url).headers(headers);
            if let Some(body) = &body {
                request = request.body(body.to_vec());
            }
            let outcome = match request.send().await {
                Ok(response) => {
                    let status = response.status();
                    if status.is_success() {
                        response
                            .bytes()
                            .await
                            .map(|bytes| Zeroizing::new(bytes.to_vec()))
                            .map_err(|_| KmsError::unavailable())
                    } else {
                        failed_status = Some(status);
                        Err(classify(status))
                    }
                }
                Err(_) => Err(KmsError::unavailable()),
            };
            match outcome {
                Err(error) if error.is_retryable() => match delays.next() {
                    Some(delay) => tokio::time::sleep(*delay).await,
                    None => return finish(Err(error), failed_status),
                },
                other => return finish(other, failed_status),
            }
        }
    }

    async fn post<Request: Serialize, Response: for<'de> Deserialize<'de>>(
        &self,
        key: &KmsKeyId,
        operation: &str,
        request: &Request,
    ) -> Result<Response, KmsError> {
        let body = serde_json::to_vec(request).map_err(|_| KmsError::refused())?;
        let response = self
            .call(Method::POST, key, operation, Some(Zeroizing::new(body)))
            .await?;
        serde_json::from_slice(&response).map_err(|_| KmsError::refused())
    }

    async fn seal(
        &self,
        key: &KmsKeyId,
        context: &EncryptionContext,
        plaintext: &[u8],
    ) -> Result<(KmsCiphertext, KmsKeyArn), KmsError> {
        let plaintext = Zeroizing::new(STANDARD.encode(plaintext));
        let response: EncryptResponse = self
            .post(
                key,
                "encrypt",
                &EncryptRequest {
                    plaintext: &plaintext,
                    associated_data: &STANDARD.encode(associated_data(context)),
                },
            )
            .await?;
        let ciphertext = decode(&response.ciphertext)?;
        if ciphertext.is_empty() {
            return Err(KmsError::refused());
        }
        // Recorded in the form `key_uuid` accepts back.
        let used = KmsKeyId::new(response.key_id).map_err(|_| KmsError::refused())?;
        let recorded = format!(
            "{KEY_PREFIX}{}:{}",
            self.region.as_str(),
            self.key_uuid(&used)?
        );
        let recorded = KmsKeyArn::new(recorded).map_err(|_| KmsError::refused())?;
        Ok((KmsCiphertext::new(ciphertext), recorded))
    }
}

/// Records the last failed status on the caller's span, if the call failed.
fn finish<Value>(
    result: Result<Value, KmsError>,
    failed_status: Option<StatusCode>,
) -> Result<Value, KmsError> {
    if let (Err(_), Some(status)) = (&result, failed_status) {
        Span::current().record("http.status_code", status.as_u16());
    }
    result
}

/// The purpose, the version and the whole KMS context in key order, each part
/// length-prefixed.
///
/// Built from [`EncryptionContext::kms_map`] and not from
/// [`EncryptionContext::associated_data`], which for an unmigrated context may
/// not cover the KMS map. That map may in turn name no purpose or version, so
/// both are bound here too.
fn associated_data(context: &EncryptionContext) -> Vec<u8> {
    let sorted: BTreeMap<String, String> = context.kms_map().into_iter().collect();
    let version = context.version().get().to_be_bytes();
    let parts = [context.purpose().as_str().as_bytes(), version.as_slice()]
        .into_iter()
        .chain(
            sorted
                .iter()
                .flat_map(|(key, value)| [key.as_bytes(), value.as_bytes()]),
        );
    let mut encoded = CONTEXT_DOMAIN.to_vec();
    for part in parts {
        // Context values are capped far below 4 GiB.
        let length = u32::try_from(part.len()).unwrap_or(u32::MAX);
        encoded.extend_from_slice(&length.to_be_bytes());
        encoded.extend_from_slice(part);
    }
    encoded
}

fn decode(value: &str) -> Result<Vec<u8>, KmsError> {
    STANDARD.decode(value).map_err(|_| KmsError::refused())
}

/// Throttling and server failures are retryable. No status is reported as a
/// rejected ciphertext: how Scaleway names one is not established, and a
/// caller may treat that answer as final for a row.
fn classify(status: StatusCode) -> KmsError {
    let transient = matches!(
        status,
        StatusCode::REQUEST_TIMEOUT | StatusCode::TOO_MANY_REQUESTS
    );
    if transient || status.is_server_error() {
        KmsError::unavailable()
    } else {
        KmsError::refused()
    }
}

/// Whether `signature` is exactly `SEQUENCE { INTEGER, INTEGER }` sized for
/// P-256, the DER this port promises.
fn is_der_signature(signature: &[u8]) -> bool {
    let [0x30, length, body @ ..] = signature else {
        return false;
    };
    fn after_integer(bytes: &[u8]) -> Option<&[u8]> {
        match bytes {
            &[0x02, length @ 1..=33, ref rest @ ..] => rest.get(usize::from(length)..),
            _ => None,
        }
    }
    usize::from(*length) == body.len()
        && after_integer(body)
            .and_then(after_integer)
            .is_some_and(<[u8]>::is_empty)
}

/// The DER inside a `PUBLIC KEY` PEM block.
fn public_key_der(pem: &str) -> Result<Vec<u8>, KmsError> {
    let body = pem
        .trim()
        .strip_prefix("-----BEGIN PUBLIC KEY-----")
        .and_then(|rest| rest.strip_suffix("-----END PUBLIC KEY-----"))
        .ok_or(KmsError::refused())?;
    let compact: String = body.split_ascii_whitespace().collect();
    decode(&compact)
}

#[async_trait::async_trait]
impl Kms for ScalewayKms {
    #[tracing::instrument(
        name = "kms.encrypt",
        skip_all,
        fields(
            kms.purpose = context.purpose().as_str(),
            kms.key_id = key.as_str(),
            kms.outcome = tracing::field::Empty,
            http.status_code = tracing::field::Empty,
        ),
        err,
    )]
    async fn encrypt(
        &self,
        key: &KmsKeyId,
        context: &EncryptionContext,
        plaintext: &Plaintext,
    ) -> Result<(KmsCiphertext, KmsKeyArn), KmsError> {
        let result = self.seal(key, context, plaintext.expose()).await;
        record_outcome(&result);
        result
    }

    #[tracing::instrument(
        name = "kms.decrypt",
        skip_all,
        fields(
            kms.purpose = context.purpose().as_str(),
            kms.key_id = key.as_str(),
            kms.outcome = tracing::field::Empty,
            http.status_code = tracing::field::Empty,
        ),
        err,
    )]
    async fn decrypt(
        &self,
        key: &KmsKeyId,
        ciphertext: &KmsCiphertext,
        context: &EncryptionContext,
    ) -> Result<Plaintext, KmsError> {
        let result = async {
            let response: DecryptResponse = self
                .post(
                    key,
                    "decrypt",
                    &DecryptRequest {
                        ciphertext: &STANDARD.encode(ciphertext.as_bytes()),
                        associated_data: &STANDARD.encode(associated_data(context)),
                    },
                )
                .await?;
            let encoded = Zeroizing::new(response.plaintext);
            // Sized up front: a failed decode leaves its bytes here to be wiped.
            let mut decoded = Zeroizing::new(Vec::with_capacity(encoded.len()));
            STANDARD
                .decode_vec(encoded.as_bytes(), &mut decoded)
                .map_err(|_| KmsError::refused())?;
            Ok(Plaintext::new(std::mem::take(&mut *decoded)))
        }
        .await;
        record_outcome(&result);
        result
    }

    #[tracing::instrument(
        name = "kms.generate_data_key",
        skip_all,
        fields(
            kms.purpose = context.purpose().as_str(),
            kms.key_id = key.as_str(),
            kms.outcome = tracing::field::Empty,
            http.status_code = tracing::field::Empty,
        ),
        err,
    )]
    async fn generate_data_key(
        &self,
        key: &KmsKeyId,
        context: &EncryptionContext,
    ) -> Result<GeneratedDataKey, KmsError> {
        let result = async {
            let mut bytes = Zeroizing::new([0_u8; DATA_KEY_LENGTH]);
            OsRng
                .try_fill_bytes(bytes.as_mut_slice())
                .map_err(|_| KmsError::unavailable())?;
            let (ciphertext, kms_key_id) = self.seal(key, context, bytes.as_slice()).await?;
            Ok(GeneratedDataKey {
                plaintext: DataKey::from_bytes(bytes.as_slice())
                    .map_err(|_| KmsError::refused())?,
                ciphertext,
                kms_key_id,
            })
        }
        .await;
        record_outcome(&result);
        result
    }
}

#[async_trait::async_trait]
impl KmsSigning for ScalewayKms {
    #[tracing::instrument(
        name = "kms.public_key",
        skip_all,
        fields(kms.key_id = key.as_str(), http.status_code = tracing::field::Empty),
        err,
    )]
    async fn public_key(&self, key: &KmsKeyId) -> Result<(Vec<u8>, String), KmsError> {
        let id = self.key_uuid(key)?.to_owned();
        let response = self.call(Method::GET, key, "public-key", None).await?;
        let response: PublicKeyResponse =
            serde_json::from_slice(&response).map_err(|_| KmsError::refused())?;
        Ok((public_key_der(&response.pem)?, id))
    }

    #[tracing::instrument(
        name = "kms.sign",
        skip_all,
        fields(
            kms.key_id = key.as_str(),
            kms.outcome = tracing::field::Empty,
            http.status_code = tracing::field::Empty,
        ),
        err,
    )]
    async fn sign_digest(&self, key: &KmsKeyId, digest: &[u8]) -> Result<Vec<u8>, KmsError> {
        let result = async {
            if digest.len() != 32 {
                return Err(KmsError::refused());
            }
            let response: SignResponse = self
                .post(
                    key,
                    "sign",
                    &SignRequest {
                        digest: &STANDARD.encode(digest),
                    },
                )
                .await?;
            let signature = decode(&response.signature)?;
            if is_der_signature(&signature) {
                Ok(signature)
            } else {
                Err(KmsError::refused())
            }
        }
        .await;
        record_outcome(&result);
        result
    }
}

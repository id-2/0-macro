//! W3C WebAuthn §7 cryptographic verification, PostgreSQL credential/challenge storage,
//! and short-lived pre-passkey registration session custody (RX-02).
//!
//! All cryptographic verification uses audited primitives from `p256`, `rsa`, and `sha2`.

use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};

use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, AeadCore, KeyInit, OsRng, Payload},
};
use axum::http::{HeaderMap, header};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE, URL_SAFE_NO_PAD},
};
use chrono::{DateTime, Duration, Utc};
use rox_auth::constant::{
    ROX_HOST_ACCESS_TOKEN_COOKIE, SessionCookieScope, legacy_access_token_cookie_name,
};
use rox_db_client::user::account::{AccountStatus, ensure_account_link_in_tx};
use rox_env::Environment;
use p256::{
    EncodedPoint,
    ecdsa::{Signature as P256Signature, VerifyingKey as P256VerifyingKey},
};
use rand::RngCore;
use rsa::{
    BigUint, RsaPublicKey,
    pkcs1v15::{Signature as RsaSignature, VerifyingKey as RsaVerifyingKey},
};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};
use uuid::Uuid;
use zeroize::Zeroizing;

/// Authenticator data flag: User Present (UP, bit 0).
pub const FLAG_UP: u8 = 0x01;
/// Authenticator data flag: User Verified (UV, bit 2).
pub const FLAG_UV: u8 = 0x04;
/// Authenticator data flag: Backup Eligibility (BE, bit 3).
pub const FLAG_BE: u8 = 0x08;
/// Authenticator data flag: Backup State (BS, bit 4).
pub const FLAG_BS: u8 = 0x10;
/// Authenticator data flag: Attested credential data included (AT, bit 6).
pub const FLAG_AT: u8 = 0x40;
/// Authenticator data flag: Extension data included (ED, bit 7).
pub const FLAG_ED: u8 = 0x80;

/// Default WebAuthn challenge TTL (5 minutes).
pub const CHALLENGE_TTL_SECONDS: i64 = 5 * 60;
/// Short pre-passkey registration session TTL (15 minutes).
pub const REGISTRATION_SESSION_TTL_SECONDS: i64 = 15 * 60;
/// Default freshness window for session-bound passkey step-up reauthentication (15 minutes).
pub const SESSION_STEPUP_TTL_SECONDS: i64 = 15 * 60;

const REG_SESSION_AES_GCM_NONCE_BYTES: usize = 12;
const REG_SESSION_MIN_SEALED_BYTES: usize = REG_SESSION_AES_GCM_NONCE_BYTES + 16;

const MAX_CBOR_DEPTH: usize = 16;
const MAX_CREDENTIAL_ID_LEN: usize = 1023;
const MIN_AUTH_DATA_LEN: usize = 37;

/// Errors returned by WebAuthn verification, storage, and registration session checks.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WebAuthnError {
    #[error("malformed base64 encoding")]
    MalformedBase64,
    #[error("malformed clientDataJSON")]
    MalformedClientDataJson,
    #[error("unexpected clientDataJSON type: expected {expected}, got {actual}")]
    UnexpectedClientDataType {
        expected: &'static str,
        actual: String,
    },
    #[error("challenge mismatch")]
    ChallengeMismatch,
    #[error("origin mismatch: expected {expected}, got {actual}")]
    OriginMismatch { expected: String, actual: String },
    #[error("cross-origin WebAuthn ceremonies are not allowed")]
    CrossOriginNotAllowed,
    #[error("malformed CBOR: {0}")]
    MalformedCbor(&'static str),
    #[error("malformed attestationObject: {0}")]
    MalformedAttestationObject(&'static str),
    #[error("malformed authenticatorData: {0}")]
    MalformedAuthenticatorData(&'static str),
    #[error("rpIdHash mismatch")]
    RpIdHashMismatch,
    #[error("user presence (UP) flag is required")]
    UserPresenceRequired,
    #[error("user verification (UV) flag is required")]
    UserVerificationRequired,
    #[error("invalid authenticator flags (BS cannot be set without BE)")]
    InvalidAuthenticatorFlags,
    #[error("registration authenticatorData is missing attested credential data")]
    MissingAttestedCredentialData,
    #[error("credential id does not match attested credential data")]
    CredentialIdMismatch,
    #[error("unsupported COSE public key algorithm")]
    UnsupportedAlgorithm,
    #[error("invalid COSE public key: {0}")]
    InvalidPublicKey(&'static str),
    #[error("invalid assertion signature")]
    InvalidSignature,
    #[error("authenticator sign_count regression (stored={stored}, received={received})")]
    SignCountRegression { stored: u32, received: u32 },
    #[error("challenge not found, expired, or already used")]
    ChallengeNotFoundOrExpired,
    #[error("credential not found")]
    CredentialNotFound,
    #[error("credential id already registered")]
    DuplicateCredential,
    #[error("cannot revoke the last active passkey on an account")]
    CannotRevokeLastCredential,
    #[error("account not found")]
    AccountNotFound,
    #[error("registration session not found or expired")]
    RegistrationSessionNotFoundOrExpired,
    #[error("registration session does not match this ceremony")]
    RegistrationSessionMismatch,
    #[error("database error: {0}")]
    Database(String),
}

/// Relying Party verification parameters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebAuthnConfig {
    pub rp_id: String,
    pub expected_origin: String,
    pub require_user_verification: bool,
}

impl WebAuthnConfig {
    /// Builds a config with explicit `rp_id` and normalized `expected_origin`.
    pub fn new(rp_id: impl Into<String>, expected_origin: impl Into<String>) -> Self {
        let raw_origin = expected_origin.into();
        let expected_origin = normalize_origin(&raw_origin).unwrap_or(raw_origin);
        Self {
            rp_id: rp_id.into().trim().to_ascii_lowercase(),
            expected_origin,
            require_user_verification: false,
        }
    }

    /// Reads Relying Party origin and RP ID from environment variables.
    ///
    /// Precedence:
    /// - Origin: `ROX_WEBAUTHN_ORIGIN`, then `FRONTEND_ORIGIN`, then environment default
    ///   (`https://app.rox.one` in production, `https://dev.rox.one` in develop,
    ///   `http://localhost:3000` in local).
    /// - RP ID: `ROX_WEBAUTHN_RP_ID`, else hostname of `expected_origin`.
    pub fn from_env() -> Self {
        let default_origin = match Environment::new_or_prod() {
            Environment::Production => "https://app.rox.one".to_string(),
            Environment::Develop => "https://dev.rox.one".to_string(),
            Environment::Local => {
                let port = std::env::var("FRONTEND_PORT").unwrap_or_else(|_| "3000".to_string());
                format!("http://localhost:{port}")
            }
        };

        let raw_origin = std::env::var("ROX_WEBAUTHN_ORIGIN")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .or_else(|| {
                std::env::var("FRONTEND_ORIGIN")
                    .ok()
                    .filter(|v| !v.trim().is_empty())
            })
            .unwrap_or(default_origin);

        let expected_origin =
            normalize_origin(&raw_origin).unwrap_or_else(|| "https://app.rox.one".to_string());

        let rp_id = std::env::var("ROX_WEBAUTHN_RP_ID")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .or_else(|| {
                url::Url::parse(&expected_origin)
                    .ok()
                    .and_then(|url| url.host_str().map(str::to_owned))
            })
            .unwrap_or_else(|| "app.rox.one".to_string())
            .trim()
            .to_ascii_lowercase();

        let require_user_verification = std::env::var("ROX_WEBAUTHN_REQUIRE_UV")
            .ok()
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("true") || v.trim() == "1");

        Self {
            rp_id,
            expected_origin,
            require_user_verification,
        }
    }

    /// SHA-256 digest of the UTF-8 RP ID string (W3C WebAuthn §7.1 step 13 / §7.2 step 15).
    pub fn rp_id_hash(&self) -> [u8; 32] {
        Sha256::digest(self.rp_id.as_bytes()).into()
    }
}

/// Normalizes a URL or origin string to RFC 6454 ASCII origin serialization (no trailing slash).
pub fn normalize_origin(raw: &str) -> Option<String> {
    let url = url::Url::parse(raw.trim()).ok()?;
    let origin = url.origin().ascii_serialization();
    if origin == "null" { None } else { Some(origin) }
}

/// WebAuthn ceremony type matching `webauthn_challenges.ceremony`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChallengeCeremony {
    Register,
    Assert,
    Recovery,
}

impl ChallengeCeremony {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Register => "register",
            Self::Assert => "assert",
            Self::Recovery => "recovery",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "register" | "enroll" => Some(Self::Register),
            "assert" | "login" => Some(Self::Assert),
            "recovery" => Some(Self::Recovery),
            _ => None,
        }
    }
}

/// Persisted one-time challenge row from `webauthn_challenges`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredChallenge {
    pub id: Uuid,
    pub attempt_id: Uuid,
    pub account_id: Option<Uuid>,
    pub email: String,
    pub ceremony: ChallengeCeremony,
    pub challenge_b64: String,
    pub expires_at: DateTime<Utc>,
    pub consumed_at: Option<DateTime<Utc>>,
}

/// Persisted passkey credential row from `webauthn_credentials`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredCredential {
    pub id: Uuid,
    pub account_id: Uuid,
    pub credential_id: Vec<u8>,
    pub public_key_cose: Vec<u8>,
    pub sign_count: u32,
    pub backup_eligible: bool,
    pub backup_state: bool,
    pub transports: Vec<String>,
    pub label: Option<String>,
    pub revoked_at: Option<DateTime<Utc>>,
}

/// Registration payload submitted by the client after `navigator.credentials.create`.
#[derive(Clone, Debug)]
pub struct RegistrationInput<'a> {
    pub credential_id: Option<&'a str>,
    pub client_data_json: &'a str,
    pub attestation_object: &'a str,
}

/// Verified outputs from a WebAuthn registration ceremony (W3C §7.1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedRegistration {
    pub credential_id: Vec<u8>,
    pub credential_id_b64: String,
    pub public_key_cose: Vec<u8>,
    pub sign_count: u32,
    pub backup_eligible: bool,
    pub backup_state: bool,
    pub user_verified: bool,
    pub aaguid: [u8; 16],
    pub attestation_fmt: String,
}

/// Assertion payload submitted by the client after `navigator.credentials.get`.
#[derive(Clone, Debug)]
pub struct AssertionInput<'a> {
    pub credential_id: &'a str,
    pub client_data_json: &'a str,
    pub authenticator_data: &'a str,
    pub signature: &'a str,
}

/// Verified outputs from a WebAuthn assertion ceremony (W3C §7.2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedAssertion {
    pub new_sign_count: u32,
    pub backup_eligible: bool,
    pub backup_state: bool,
    pub user_verified: bool,
}

/// Parsed `attestedCredentialData` section of `authenticatorData`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttestedCredentialData {
    pub aaguid: [u8; 16],
    pub credential_id: Vec<u8>,
    pub public_key_cose: Vec<u8>,
}

/// Parsed W3C WebAuthn `authenticatorData` structure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedAuthenticatorData {
    pub rp_id_hash: [u8; 32],
    pub flags: u8,
    pub sign_count: u32,
    pub attested_credential_data: Option<AttestedCredentialData>,
}

impl ParsedAuthenticatorData {
    pub fn user_present(&self) -> bool {
        (self.flags & FLAG_UP) != 0
    }

    pub fn user_verified(&self) -> bool {
        (self.flags & FLAG_UV) != 0
    }

    pub fn backup_eligible(&self) -> bool {
        (self.flags & FLAG_BE) != 0
    }

    pub fn backup_state(&self) -> bool {
        (self.flags & FLAG_BS) != 0
    }

    pub fn has_attested_credential_data(&self) -> bool {
        (self.flags & FLAG_AT) != 0
    }
}

/// Supported COSE public keys (ES256 P-256 and RS256 RSA PKCS#1 v1.5 SHA-256).
#[derive(Clone, Debug)]
pub enum CosePublicKey {
    Es256(P256VerifyingKey),
    Rs256(RsaVerifyingKey<Sha256>),
}

/// Account passkey state read from PostgreSQL during post-OTP session gating.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountPasskeyState {
    pub account_id: Option<Uuid>,
    pub status: Option<AccountStatus>,
    pub active_passkey_count: i64,
}

/// Decodes a base64url (no-pad or padded) or standard base64 payload.
pub fn decode_b64_bytes(raw: &str) -> Result<Vec<u8>, WebAuthnError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(WebAuthnError::MalformedBase64);
    }
    URL_SAFE_NO_PAD
        .decode(trimmed)
        .or_else(|_| URL_SAFE.decode(trimmed))
        .or_else(|_| STANDARD.decode(trimmed))
        .map_err(|_| WebAuthnError::MalformedBase64)
}

/// Decodes `clientDataJSON` preserving the exact raw bytes signed by the authenticator.
fn decode_client_data_bytes(raw: &str) -> Result<Vec<u8>, WebAuthnError> {
    let trimmed = raw.trim();
    if trimmed.starts_with('{') {
        return Ok(trimmed.as_bytes().to_vec());
    }
    decode_b64_bytes(trimmed)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct CollectedClientData {
    #[serde(rename = "type")]
    ceremony_type: String,
    challenge: String,
    origin: String,
    #[serde(default)]
    cross_origin: Option<bool>,
}

fn verify_client_data_json(
    raw_client_data: &str,
    expected_type: &'static str,
    expected_challenge: &str,
    expected_origin: &str,
) -> Result<Vec<u8>, WebAuthnError> {
    let client_data_bytes = decode_client_data_bytes(raw_client_data)?;
    let parsed: CollectedClientData = serde_json::from_slice(&client_data_bytes)
        .map_err(|_| WebAuthnError::MalformedClientDataJson)?;

    if parsed.ceremony_type != expected_type {
        return Err(WebAuthnError::UnexpectedClientDataType {
            expected: expected_type,
            actual: parsed.ceremony_type,
        });
    }

    if !constant_time_eq(parsed.challenge.as_bytes(), expected_challenge.as_bytes()) {
        return Err(WebAuthnError::ChallengeMismatch);
    }

    let normalized_expected =
        normalize_origin(expected_origin).unwrap_or_else(|| expected_origin.to_owned());
    let normalized_actual = normalize_origin(&parsed.origin).unwrap_or(parsed.origin);
    if normalized_actual != normalized_expected {
        return Err(WebAuthnError::OriginMismatch {
            expected: normalized_expected,
            actual: normalized_actual,
        });
    }

    if parsed.cross_origin == Some(true) {
        return Err(WebAuthnError::CrossOriginNotAllowed);
    }

    Ok(client_data_bytes)
}

/// Minimal strict RFC 8949 CBOR value representation for WebAuthn attestationObject and COSE_Key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CborValue {
    Unsigned(u64),
    Negative(i64),
    Bytes(Vec<u8>),
    Text(String),
    Array(Vec<CborValue>),
    Map(Vec<(CborValue, CborValue)>),
    Bool(bool),
    Null,
}

impl CborValue {
    fn as_int(&self) -> Option<i64> {
        match *self {
            Self::Unsigned(v) => i64::try_from(v).ok(),
            Self::Negative(v) => Some(v),
            _ => None,
        }
    }

    fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            Self::Bytes(b) => Some(b.as_slice()),
            _ => None,
        }
    }

    fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(s) => Some(s.as_str()),
            _ => None,
        }
    }

    fn as_map(&self) -> Option<&[(CborValue, CborValue)]> {
        match self {
            Self::Map(entries) => Some(entries.as_slice()),
            _ => None,
        }
    }

    fn map_get_text(&self, key: &str) -> Option<&CborValue> {
        self.as_map()?.iter().find_map(|(k, v)| match k {
            CborValue::Text(s) if s == key => Some(v),
            _ => None,
        })
    }

    fn map_get_int(&self, key: i64) -> Option<&CborValue> {
        self.as_map()?
            .iter()
            .find_map(|(k, v)| (k.as_int() == Some(key)).then_some(v))
    }
}

/// Decodes one CBOR data item from the front of `bytes`, returning `(value, bytes_consumed)`.
pub fn decode_cbor_prefix(bytes: &[u8]) -> Result<(CborValue, usize), WebAuthnError> {
    let mut cursor = 0usize;
    let value = decode_cbor_item(bytes, &mut cursor, 0)?;
    Ok((value, cursor))
}

/// Decodes one CBOR data item and verifies no trailing bytes remain.
pub fn decode_cbor_exact(bytes: &[u8]) -> Result<CborValue, WebAuthnError> {
    let (value, consumed) = decode_cbor_prefix(bytes)?;
    if consumed != bytes.len() {
        return Err(WebAuthnError::MalformedCbor(
            "trailing bytes after CBOR item",
        ));
    }
    Ok(value)
}

fn read_cbor_arg(bytes: &[u8], cursor: &mut usize, ai: u8) -> Result<u64, WebAuthnError> {
    match ai {
        0..=23 => Ok(u64::from(ai)),
        24 => {
            if *cursor + 1 > bytes.len() {
                return Err(WebAuthnError::MalformedCbor("unexpected EOF in 1-byte arg"));
            }
            let val = u64::from(bytes[*cursor]);
            *cursor += 1;
            Ok(val)
        }
        25 => {
            if *cursor + 2 > bytes.len() {
                return Err(WebAuthnError::MalformedCbor("unexpected EOF in 2-byte arg"));
            }
            let val = u16::from_be_bytes([bytes[*cursor], bytes[*cursor + 1]]);
            *cursor += 2;
            Ok(u64::from(val))
        }
        26 => {
            if *cursor + 4 > bytes.len() {
                return Err(WebAuthnError::MalformedCbor("unexpected EOF in 4-byte arg"));
            }
            let val = u32::from_be_bytes([
                bytes[*cursor],
                bytes[*cursor + 1],
                bytes[*cursor + 2],
                bytes[*cursor + 3],
            ]);
            *cursor += 4;
            Ok(u64::from(val))
        }
        27 => {
            if *cursor + 8 > bytes.len() {
                return Err(WebAuthnError::MalformedCbor("unexpected EOF in 8-byte arg"));
            }
            let val = u64::from_be_bytes([
                bytes[*cursor],
                bytes[*cursor + 1],
                bytes[*cursor + 2],
                bytes[*cursor + 3],
                bytes[*cursor + 4],
                bytes[*cursor + 5],
                bytes[*cursor + 6],
                bytes[*cursor + 7],
            ]);
            *cursor += 8;
            Ok(val)
        }
        _ => Err(WebAuthnError::MalformedCbor(
            "unsupported CBOR additional info",
        )),
    }
}

fn decode_cbor_item(
    bytes: &[u8],
    cursor: &mut usize,
    depth: usize,
) -> Result<CborValue, WebAuthnError> {
    if depth > MAX_CBOR_DEPTH {
        return Err(WebAuthnError::MalformedCbor(
            "max CBOR nesting depth exceeded",
        ));
    }
    if *cursor >= bytes.len() {
        return Err(WebAuthnError::MalformedCbor("unexpected EOF"));
    }
    let initial = bytes[*cursor];
    *cursor += 1;
    let major = initial >> 5;
    let ai = initial & 0x1f;

    match major {
        0 => {
            let val = read_cbor_arg(bytes, cursor, ai)?;
            Ok(CborValue::Unsigned(val))
        }
        1 => {
            let arg = read_cbor_arg(bytes, cursor, ai)?;
            let as_i128 = -1i128 - i128::from(arg);
            let val = i64::try_from(as_i128)
                .map_err(|_| WebAuthnError::MalformedCbor("negative integer out of range"))?;
            Ok(CborValue::Negative(val))
        }
        2 => {
            let len = usize::try_from(read_cbor_arg(bytes, cursor, ai)?)
                .map_err(|_| WebAuthnError::MalformedCbor("byte string length overflow"))?;
            let end = cursor
                .checked_add(len)
                .ok_or(WebAuthnError::MalformedCbor("byte string offset overflow"))?;
            if end > bytes.len() {
                return Err(WebAuthnError::MalformedCbor("truncated byte string"));
            }
            let slice = bytes[*cursor..end].to_vec();
            *cursor = end;
            Ok(CborValue::Bytes(slice))
        }
        3 => {
            let len = usize::try_from(read_cbor_arg(bytes, cursor, ai)?)
                .map_err(|_| WebAuthnError::MalformedCbor("text string length overflow"))?;
            let end = cursor
                .checked_add(len)
                .ok_or(WebAuthnError::MalformedCbor("text string offset overflow"))?;
            if end > bytes.len() {
                return Err(WebAuthnError::MalformedCbor("truncated text string"));
            }
            let text = std::str::from_utf8(&bytes[*cursor..end])
                .map_err(|_| WebAuthnError::MalformedCbor("invalid UTF-8 in text string"))?
                .to_owned();
            *cursor = end;
            Ok(CborValue::Text(text))
        }
        4 => {
            let count = usize::try_from(read_cbor_arg(bytes, cursor, ai)?)
                .map_err(|_| WebAuthnError::MalformedCbor("array length overflow"))?;
            if count > bytes.len().saturating_sub(*cursor) {
                return Err(WebAuthnError::MalformedCbor(
                    "array exceeds remaining input",
                ));
            }
            let mut items = Vec::with_capacity(count);
            for _ in 0..count {
                items.push(decode_cbor_item(bytes, cursor, depth + 1)?);
            }
            Ok(CborValue::Array(items))
        }
        5 => {
            let count = usize::try_from(read_cbor_arg(bytes, cursor, ai)?)
                .map_err(|_| WebAuthnError::MalformedCbor("map length overflow"))?;
            if count.saturating_mul(2) > bytes.len().saturating_sub(*cursor) {
                return Err(WebAuthnError::MalformedCbor("map exceeds remaining input"));
            }
            let mut entries = Vec::with_capacity(count);
            for _ in 0..count {
                let key = decode_cbor_item(bytes, cursor, depth + 1)?;
                let val = decode_cbor_item(bytes, cursor, depth + 1)?;
                entries.push((key, val));
            }
            Ok(CborValue::Map(entries))
        }
        6 => {
            let _tag = read_cbor_arg(bytes, cursor, ai)?;
            decode_cbor_item(bytes, cursor, depth + 1)
        }
        7 => match ai {
            20 => Ok(CborValue::Bool(false)),
            21 => Ok(CborValue::Bool(true)),
            22 | 23 => Ok(CborValue::Null),
            24 => {
                if *cursor + 1 > bytes.len() {
                    return Err(WebAuthnError::MalformedCbor("truncated simple value"));
                }
                *cursor += 1;
                Ok(CborValue::Null)
            }
            25 => {
                if *cursor + 2 > bytes.len() {
                    return Err(WebAuthnError::MalformedCbor("truncated float16"));
                }
                *cursor += 2;
                Ok(CborValue::Null)
            }
            26 => {
                if *cursor + 4 > bytes.len() {
                    return Err(WebAuthnError::MalformedCbor("truncated float32"));
                }
                *cursor += 4;
                Ok(CborValue::Null)
            }
            27 => {
                if *cursor + 8 > bytes.len() {
                    return Err(WebAuthnError::MalformedCbor("truncated float64"));
                }
                *cursor += 8;
                Ok(CborValue::Null)
            }
            _ => Err(WebAuthnError::MalformedCbor("unsupported simple value")),
        },
        _ => Err(WebAuthnError::MalformedCbor("invalid major type")),
    }
}

/// Parses binary `authenticatorData` per W3C WebAuthn §6.1.
pub fn parse_authenticator_data(bytes: &[u8]) -> Result<ParsedAuthenticatorData, WebAuthnError> {
    if bytes.len() < MIN_AUTH_DATA_LEN {
        return Err(WebAuthnError::MalformedAuthenticatorData(
            "authenticatorData shorter than 37 bytes",
        ));
    }

    let mut rp_id_hash = [0u8; 32];
    rp_id_hash.copy_from_slice(&bytes[0..32]);
    let flags = bytes[32];
    let sign_count = u32::from_be_bytes([bytes[33], bytes[34], bytes[35], bytes[36]]);

    // W3C WebAuthn L3: Backup State (BS) MUST NOT be 1 when Backup Eligibility (BE) is 0.
    if (flags & FLAG_BS) != 0 && (flags & FLAG_BE) == 0 {
        return Err(WebAuthnError::InvalidAuthenticatorFlags);
    }

    let mut offset = MIN_AUTH_DATA_LEN;
    let attested_credential_data = if (flags & FLAG_AT) != 0 {
        if bytes.len() < offset + 18 {
            return Err(WebAuthnError::MalformedAuthenticatorData(
                "truncated attestedCredentialData header",
            ));
        }
        let mut aaguid = [0u8; 16];
        aaguid.copy_from_slice(&bytes[offset..offset + 16]);
        offset += 16;

        let cred_id_len = usize::from(u16::from_be_bytes([bytes[offset], bytes[offset + 1]]));
        offset += 2;
        if cred_id_len == 0 || cred_id_len > MAX_CREDENTIAL_ID_LEN {
            return Err(WebAuthnError::MalformedAuthenticatorData(
                "invalid credentialId length",
            ));
        }
        if bytes.len() < offset + cred_id_len {
            return Err(WebAuthnError::MalformedAuthenticatorData(
                "truncated credentialId",
            ));
        }
        let credential_id = bytes[offset..offset + cred_id_len].to_vec();
        offset += cred_id_len;

        let remaining = &bytes[offset..];
        let (cose_val, consumed) = decode_cbor_prefix(remaining)?;
        if cose_val.as_map().is_none() {
            return Err(WebAuthnError::MalformedAuthenticatorData(
                "credentialPublicKey must be a CBOR map",
            ));
        }
        let public_key_cose = remaining[..consumed].to_vec();
        offset += consumed;

        Some(AttestedCredentialData {
            aaguid,
            credential_id,
            public_key_cose,
        })
    } else {
        None
    };

    if (flags & FLAG_ED) != 0 {
        let ext_slice = &bytes[offset..];
        let (ext_val, consumed) = decode_cbor_prefix(ext_slice)?;
        if ext_val.as_map().is_none() || consumed != ext_slice.len() {
            return Err(WebAuthnError::MalformedAuthenticatorData(
                "extensions must be a single CBOR map",
            ));
        }
    } else if offset != bytes.len() {
        return Err(WebAuthnError::MalformedAuthenticatorData(
            "unexpected trailing bytes without ED flag",
        ));
    }

    Ok(ParsedAuthenticatorData {
        rp_id_hash,
        flags,
        sign_count,
        attested_credential_data,
    })
}

/// Parses a COSE_Key CBOR map into a verified cryptographic key (ES256 or RS256).
pub fn parse_cose_public_key(cose_bytes: &[u8]) -> Result<CosePublicKey, WebAuthnError> {
    let cose = decode_cbor_exact(cose_bytes)?;
    if cose.as_map().is_none() {
        return Err(WebAuthnError::InvalidPublicKey("COSE_Key must be a map"));
    }

    let kty = cose
        .map_get_int(1)
        .and_then(CborValue::as_int)
        .ok_or(WebAuthnError::InvalidPublicKey("missing kty (1)"))?;
    let alg = cose
        .map_get_int(3)
        .and_then(CborValue::as_int)
        .ok_or(WebAuthnError::InvalidPublicKey("missing alg (3)"))?;

    match (kty, alg) {
        // ES256: EC2 (kty=2), ES256 (alg=-7), P-256 (crv=1)
        (2, -7) => {
            let crv = cose
                .map_get_int(-1)
                .and_then(CborValue::as_int)
                .ok_or(WebAuthnError::InvalidPublicKey("missing crv (-1)"))?;
            if crv != 1 {
                return Err(WebAuthnError::UnsupportedAlgorithm);
            }
            let x = cose
                .map_get_int(-2)
                .and_then(CborValue::as_bytes)
                .ok_or(WebAuthnError::InvalidPublicKey("missing x (-2)"))?;
            let y = cose
                .map_get_int(-3)
                .and_then(CborValue::as_bytes)
                .ok_or(WebAuthnError::InvalidPublicKey("missing y (-3)"))?;
            if x.len() != 32 || y.len() != 32 {
                return Err(WebAuthnError::InvalidPublicKey(
                    "P-256 coordinates must be 32 bytes each",
                ));
            }
            let mut sec1 = [0u8; 65];
            sec1[0] = 0x04;
            sec1[1..33].copy_from_slice(x);
            sec1[33..65].copy_from_slice(y);
            let encoded_point = EncodedPoint::from_bytes(sec1)
                .map_err(|_| WebAuthnError::InvalidPublicKey("invalid SEC1 point"))?;
            let verifying_key = P256VerifyingKey::from_encoded_point(&encoded_point)
                .map_err(|_| WebAuthnError::InvalidPublicKey("point not on P-256 curve"))?;
            Ok(CosePublicKey::Es256(verifying_key))
        }
        // RS256: RSA (kty=3), RS256 (alg=-257)
        (3, -257) => {
            let n_bytes = cose
                .map_get_int(-1)
                .and_then(CborValue::as_bytes)
                .ok_or(WebAuthnError::InvalidPublicKey("missing RSA n (-1)"))?;
            let e_bytes = cose
                .map_get_int(-2)
                .and_then(CborValue::as_bytes)
                .ok_or(WebAuthnError::InvalidPublicKey("missing RSA e (-2)"))?;
            if n_bytes.len() < 256 || e_bytes.is_empty() {
                return Err(WebAuthnError::InvalidPublicKey(
                    "RSA modulus must be at least 2048 bits",
                ));
            }
            let n = BigUint::from_bytes_be(n_bytes);
            let e = BigUint::from_bytes_be(e_bytes);
            let rsa_pub = RsaPublicKey::new(n, e)
                .map_err(|_| WebAuthnError::InvalidPublicKey("invalid RSA public key"))?;
            Ok(CosePublicKey::Rs256(RsaVerifyingKey::<Sha256>::new(
                rsa_pub,
            )))
        }
        _ => Err(WebAuthnError::UnsupportedAlgorithm),
    }
}

/// Verifies a WebAuthn registration ceremony per W3C WebAuthn §7.1.
pub fn verify_registration(
    config: &WebAuthnConfig,
    expected_challenge: &str,
    input: &RegistrationInput<'_>,
) -> Result<VerifiedRegistration, WebAuthnError> {
    let _client_data_bytes = verify_client_data_json(
        input.client_data_json,
        "webauthn.create",
        expected_challenge,
        &config.expected_origin,
    )?;

    let attestation_bytes = decode_b64_bytes(input.attestation_object)?;
    let attestation = decode_cbor_exact(&attestation_bytes)?;
    if attestation.as_map().is_none() {
        return Err(WebAuthnError::MalformedAttestationObject(
            "attestationObject must be a CBOR map",
        ));
    }

    let attestation_fmt = attestation
        .map_get_text("fmt")
        .and_then(CborValue::as_text)
        .ok_or(WebAuthnError::MalformedAttestationObject("missing fmt"))?
        .to_owned();
    let auth_data_bytes = attestation
        .map_get_text("authData")
        .and_then(CborValue::as_bytes)
        .ok_or(WebAuthnError::MalformedAttestationObject(
            "missing authData",
        ))?;
    let _att_stmt = attestation
        .map_get_text("attStmt")
        .and_then(CborValue::as_map)
        .ok_or(WebAuthnError::MalformedAttestationObject("missing attStmt"))?;

    let auth_data = parse_authenticator_data(auth_data_bytes)?;

    if !constant_time_eq(&auth_data.rp_id_hash, &config.rp_id_hash()) {
        return Err(WebAuthnError::RpIdHashMismatch);
    }
    if !auth_data.user_present() {
        return Err(WebAuthnError::UserPresenceRequired);
    }
    if config.require_user_verification && !auth_data.user_verified() {
        return Err(WebAuthnError::UserVerificationRequired);
    }

    let attested = auth_data
        .attested_credential_data
        .as_ref()
        .ok_or(WebAuthnError::MissingAttestedCredentialData)?;

    // Validate the COSE key up front so unsupported or invalid keys are never stored.
    let _parsed_key = parse_cose_public_key(&attested.public_key_cose)?;

    let credential_id_b64 = URL_SAFE_NO_PAD.encode(&attested.credential_id);
    if let Some(provided_id) = input.credential_id {
        let provided_bytes = decode_b64_bytes(provided_id)?;
        if provided_bytes != attested.credential_id {
            return Err(WebAuthnError::CredentialIdMismatch);
        }
    }

    Ok(VerifiedRegistration {
        credential_id: attested.credential_id.clone(),
        credential_id_b64,
        public_key_cose: attested.public_key_cose.clone(),
        sign_count: auth_data.sign_count,
        backup_eligible: auth_data.backup_eligible(),
        backup_state: auth_data.backup_state(),
        user_verified: auth_data.user_verified(),
        aaguid: attested.aaguid,
        attestation_fmt,
    })
}

/// Verifies a WebAuthn assertion ceremony per W3C WebAuthn §7.2, including real ECDSA/RSA
/// signature verification over `authenticatorData || SHA256(clientDataJSON)` and `sign_count`
/// monotonicity checking.
pub fn verify_assertion(
    config: &WebAuthnConfig,
    expected_challenge: &str,
    stored: &StoredCredential,
    input: &AssertionInput<'_>,
) -> Result<VerifiedAssertion, WebAuthnError> {
    if stored.revoked_at.is_some() {
        return Err(WebAuthnError::CredentialNotFound);
    }

    let provided_cred_id = decode_b64_bytes(input.credential_id)?;
    if provided_cred_id != stored.credential_id {
        return Err(WebAuthnError::CredentialIdMismatch);
    }

    let client_data_bytes = verify_client_data_json(
        input.client_data_json,
        "webauthn.get",
        expected_challenge,
        &config.expected_origin,
    )?;

    let auth_data_bytes = decode_b64_bytes(input.authenticator_data)?;
    let auth_data = parse_authenticator_data(&auth_data_bytes)?;

    if !constant_time_eq(&auth_data.rp_id_hash, &config.rp_id_hash()) {
        return Err(WebAuthnError::RpIdHashMismatch);
    }
    if !auth_data.user_present() {
        return Err(WebAuthnError::UserPresenceRequired);
    }
    if config.require_user_verification && !auth_data.user_verified() {
        return Err(WebAuthnError::UserVerificationRequired);
    }

    let signature_bytes = decode_b64_bytes(input.signature)?;
    let client_data_hash = Sha256::digest(&client_data_bytes);

    let mut signed_data = Vec::with_capacity(auth_data_bytes.len() + client_data_hash.len());
    signed_data.extend_from_slice(&auth_data_bytes);
    signed_data.extend_from_slice(&client_data_hash);

    let public_key = parse_cose_public_key(&stored.public_key_cose)?;
    match public_key {
        CosePublicKey::Es256(verifying_key) => {
            let signature = P256Signature::from_der(&signature_bytes)
                .map_err(|_| WebAuthnError::InvalidSignature)?;
            p256::ecdsa::signature::Verifier::verify(&verifying_key, &signed_data, &signature)
                .map_err(|_| WebAuthnError::InvalidSignature)?;
        }
        CosePublicKey::Rs256(verifying_key) => {
            let signature = RsaSignature::try_from(signature_bytes.as_slice())
                .map_err(|_| WebAuthnError::InvalidSignature)?;
            rsa::signature::Verifier::verify(&verifying_key, &signed_data, &signature)
                .map_err(|_| WebAuthnError::InvalidSignature)?;
        }
    }

    // W3C WebAuthn §7.2 step 21:
    // Synced passkeys (BE/BS) and counterless platform authenticators send sign_count = 0.
    // Whenever either the stored or received counter is nonzero, the received counter MUST
    // strictly increase; otherwise signal a cloned or replayed authenticator.
    let new_sign_count = if auth_data.sign_count == 0 && stored.sign_count == 0 {
        0
    } else if auth_data.sign_count > stored.sign_count {
        auth_data.sign_count
    } else {
        return Err(WebAuthnError::SignCountRegression {
            stored: stored.sign_count,
            received: auth_data.sign_count,
        });
    };

    Ok(VerifiedAssertion {
        new_sign_count,
        backup_eligible: auth_data.backup_eligible(),
        backup_state: auth_data.backup_state(),
        user_verified: auth_data.user_verified(),
    })
}

/// Generates a fresh 32-byte cryptographically random base64url WebAuthn challenge.
pub fn generate_challenge_b64() -> String {
    let mut bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn normalized_profile_id(email: &str) -> String {
    format!("macro|{}", email.trim().to_ascii_lowercase())
}

// ---------------------------------------------------------------------------
// PostgreSQL persistence (`webauthn_credentials` & `webauthn_challenges`)
// Uses runtime-checked `sqlx::query` so `.sqlx/` offline cache stays untouched.
// ---------------------------------------------------------------------------

/// Resolves the immutable `account_id` linked to `email`, if present.
pub async fn resolve_account_id_for_email(
    db: &PgPool,
    email: &str,
) -> Result<Option<Uuid>, WebAuthnError> {
    let profile_id = normalized_profile_id(email);
    sqlx::query_scalar::<_, Uuid>(
        r#"
        SELECT account_id
        FROM account_user_links
        WHERE LOWER(user_profile_id) = LOWER($1)
        LIMIT 1
        "#,
    )
    .bind(&profile_id)
    .fetch_optional(db)
    .await
    .map_err(|e| WebAuthnError::Database(e.to_string()))
}

/// Resolves an account ID for `email`, lazily linking a legacy `rox_user` row into
/// `accounts` + `account_user_links` when needed so existing accounts can enroll passkeys.
pub async fn resolve_or_ensure_account_id_for_email(
    db: &PgPool,
    email: &str,
) -> Result<Option<Uuid>, WebAuthnError> {
    if let Some(account_id) = resolve_account_id_for_email(db, email).await? {
        return Ok(Some(account_id));
    }

    let normalized_email = email.trim().to_ascii_lowercase();
    let Some(rox_user_id) = sqlx::query_scalar::<_, Uuid>(
        r#"
        SELECT id
        FROM rox_user
        WHERE LOWER(email) = LOWER($1)
        LIMIT 1
        "#,
    )
    .bind(&normalized_email)
    .fetch_optional(db)
    .await
    .map_err(|e| WebAuthnError::Database(e.to_string()))?
    else {
        return Ok(None);
    };

    let profile_id = normalized_profile_id(&normalized_email);
    let mut tx = db
        .begin()
        .await
        .map_err(|e| WebAuthnError::Database(e.to_string()))?;
    let account_id = ensure_account_link_in_tx(
        &mut *tx,
        rox_user_id,
        &profile_id,
        AccountStatus::Pending,
        true,
    )
    .await
    .map_err(|e| WebAuthnError::Database(e.to_string()))?;
    tx.commit()
        .await
        .map_err(|e| WebAuthnError::Database(e.to_string()))?;

    Ok(Some(account_id))
}

/// Reads the account lifecycle status and active passkey count for `email`.
pub async fn get_account_passkey_state_for_email(
    db: &PgPool,
    email: &str,
) -> Result<AccountPasskeyState, WebAuthnError> {
    let profile_id = normalized_profile_id(email);
    let row = sqlx::query(
        r#"
        SELECT
            a.id AS account_id,
            a.status AS status,
            (
                SELECT COUNT(*)
                FROM webauthn_credentials wc
                WHERE wc.account_id = a.id
                  AND wc.revoked_at IS NULL
            ) AS active_passkey_count
        FROM account_user_links l
        INNER JOIN accounts a ON a.id = l.account_id
        WHERE LOWER(l.user_profile_id) = LOWER($1)
        LIMIT 1
        "#,
    )
    .bind(&profile_id)
    .fetch_optional(db)
    .await
    .map_err(|e| WebAuthnError::Database(e.to_string()))?;

    match row {
        Some(row) => {
            let account_id: Uuid = row
                .try_get("account_id")
                .map_err(|e| WebAuthnError::Database(e.to_string()))?;
            let status_raw: String = row
                .try_get("status")
                .map_err(|e| WebAuthnError::Database(e.to_string()))?;
            let active_passkey_count: i64 = row
                .try_get("active_passkey_count")
                .map_err(|e| WebAuthnError::Database(e.to_string()))?;
            Ok(AccountPasskeyState {
                account_id: Some(account_id),
                status: AccountStatus::parse(&status_raw),
                active_passkey_count,
            })
        }
        None => Ok(AccountPasskeyState {
            account_id: None,
            status: None,
            active_passkey_count: 0,
        }),
    }
}

/// Transitions a `pending` account to `active` after passkey verification succeeds.
pub async fn activate_account_if_pending(
    db: &PgPool,
    account_id: Uuid,
) -> Result<bool, WebAuthnError> {
    let result = sqlx::query(
        r#"
        UPDATE accounts
        SET status = 'active',
            activated_at = COALESCE(activated_at, NOW())
        WHERE id = $1
          AND status = 'pending'
        "#,
    )
    .bind(account_id)
    .execute(db)
    .await
    .map_err(|e| WebAuthnError::Database(e.to_string()))?;

    Ok(result.rows_affected() > 0)
}

/// Issues and persists a one-time WebAuthn challenge bound to `(attempt_id, email, ceremony)`.
pub async fn create_challenge(
    db: &PgPool,
    attempt_id: Uuid,
    account_id: Option<Uuid>,
    email: &str,
    ceremony: ChallengeCeremony,
    ttl: Duration,
) -> Result<StoredChallenge, WebAuthnError> {
    let id = Uuid::now_v7();
    let normalized_email = email.trim().to_ascii_lowercase();
    let challenge_b64 = generate_challenge_b64();
    let expires_at = Utc::now() + ttl;

    sqlx::query(
        r#"
        INSERT INTO webauthn_challenges (
            id, attempt_id, account_id, email, ceremony, challenge_b64, expires_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(id)
    .bind(attempt_id)
    .bind(account_id)
    .bind(&normalized_email)
    .bind(ceremony.as_str())
    .bind(&challenge_b64)
    .bind(expires_at)
    .execute(db)
    .await
    .map_err(|e| WebAuthnError::Database(e.to_string()))?;

    Ok(StoredChallenge {
        id,
        attempt_id,
        account_id,
        email: normalized_email,
        ceremony,
        challenge_b64,
        expires_at,
        consumed_at: None,
    })
}

/// Atomically consumes a single unconsumed, unexpired challenge bound to `(email, ceremony)`
/// and optionally `attempt_id`. Never succeeds twice for the same challenge (replay protection).
pub async fn consume_challenge(
    db: &PgPool,
    attempt_id: Option<Uuid>,
    email: &str,
    ceremony: ChallengeCeremony,
) -> Result<StoredChallenge, WebAuthnError> {
    let normalized_email = email.trim().to_ascii_lowercase();
    let row = sqlx::query(
        r#"
        UPDATE webauthn_challenges
        SET consumed_at = NOW()
        WHERE id = (
            SELECT id
            FROM webauthn_challenges
            WHERE LOWER(email) = LOWER($1)
              AND ceremony = $2
              AND consumed_at IS NULL
              AND expires_at > NOW()
              AND ($3::UUID IS NULL OR attempt_id = $3)
            ORDER BY created_at DESC
            LIMIT 1
            FOR UPDATE SKIP LOCKED
        )
        RETURNING id, attempt_id, account_id, email, ceremony, challenge_b64, expires_at, consumed_at
        "#,
    )
    .bind(&normalized_email)
    .bind(ceremony.as_str())
    .bind(attempt_id)
    .fetch_optional(db)
    .await
    .map_err(|e| WebAuthnError::Database(e.to_string()))?;

    let Some(row) = row else {
        return Err(WebAuthnError::ChallengeNotFoundOrExpired);
    };

    let ceremony_str: String = row
        .try_get("ceremony")
        .map_err(|e| WebAuthnError::Database(e.to_string()))?;
    let parsed_ceremony = ChallengeCeremony::parse(&ceremony_str)
        .ok_or_else(|| WebAuthnError::Database("invalid ceremony in database".to_string()))?;

    Ok(StoredChallenge {
        id: row
            .try_get("id")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?,
        attempt_id: row
            .try_get("attempt_id")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?,
        account_id: row
            .try_get("account_id")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?,
        email: row
            .try_get("email")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?,
        ceremony: parsed_ceremony,
        challenge_b64: row
            .try_get("challenge_b64")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?,
        expires_at: row
            .try_get("expires_at")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?,
        consumed_at: row
            .try_get("consumed_at")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?,
    })
}

/// Reports whether `email` has at least one active (non-revoked) passkey in PostgreSQL.
pub async fn has_active_credentials_for_email(
    db: &PgPool,
    email: &str,
) -> Result<bool, WebAuthnError> {
    let profile_id = normalized_profile_id(email);
    let exists = sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM webauthn_credentials wc
            INNER JOIN account_user_links l ON l.account_id = wc.account_id
            WHERE LOWER(l.user_profile_id) = LOWER($1)
              AND wc.revoked_at IS NULL
        )
        "#,
    )
    .bind(&profile_id)
    .fetch_one(db)
    .await
    .map_err(|e| WebAuthnError::Database(e.to_string()))?;

    Ok(exists)
}

/// Lists active (non-revoked) passkey credentials for `account_id`.
pub async fn list_active_credentials_for_account(
    db: &PgPool,
    account_id: Uuid,
) -> Result<Vec<StoredCredential>, WebAuthnError> {
    let rows = sqlx::query(
        r#"
        SELECT
            id, account_id, credential_id, public_key_cose, sign_count,
            backup_eligible, backup_state, transports, label, revoked_at
        FROM webauthn_credentials
        WHERE account_id = $1
          AND revoked_at IS NULL
        ORDER BY created_at ASC
        "#,
    )
    .bind(account_id)
    .fetch_all(db)
    .await
    .map_err(|e| WebAuthnError::Database(e.to_string()))?;

    rows.into_iter().map(row_to_stored_credential).collect()
}

/// Lists active (non-revoked) credential IDs (base64url) for `email`.
pub async fn list_active_credential_ids_for_email(
    db: &PgPool,
    email: &str,
) -> Result<Vec<String>, WebAuthnError> {
    let profile_id = normalized_profile_id(email);
    let rows = sqlx::query_scalar::<_, Vec<u8>>(
        r#"
        SELECT wc.credential_id
        FROM webauthn_credentials wc
        INNER JOIN account_user_links l ON l.account_id = wc.account_id
        WHERE LOWER(l.user_profile_id) = LOWER($1)
          AND wc.revoked_at IS NULL
        ORDER BY wc.created_at ASC
        "#,
    )
    .bind(&profile_id)
    .fetch_all(db)
    .await
    .map_err(|e| WebAuthnError::Database(e.to_string()))?;

    Ok(rows
        .into_iter()
        .map(|cred_id| URL_SAFE_NO_PAD.encode(cred_id))
        .collect())
}

/// Finds an active credential owned by `email` matching `credential_id`.
pub async fn find_active_credential_for_email_and_id(
    db: &PgPool,
    email: &str,
    credential_id: &[u8],
) -> Result<Option<StoredCredential>, WebAuthnError> {
    let profile_id = normalized_profile_id(email);
    let row = sqlx::query(
        r#"
        SELECT
            wc.id, wc.account_id, wc.credential_id, wc.public_key_cose, wc.sign_count,
            wc.backup_eligible, wc.backup_state, wc.transports, wc.label, wc.revoked_at
        FROM webauthn_credentials wc
        INNER JOIN account_user_links l ON l.account_id = wc.account_id
        WHERE LOWER(l.user_profile_id) = LOWER($1)
          AND wc.credential_id = $2
          AND wc.revoked_at IS NULL
        LIMIT 1
        "#,
    )
    .bind(&profile_id)
    .bind(credential_id)
    .fetch_optional(db)
    .await
    .map_err(|e| WebAuthnError::Database(e.to_string()))?;

    row.map(row_to_stored_credential).transpose()
}

/// Stores a newly verified WebAuthn credential inside an existing PostgreSQL transaction.
pub async fn store_verified_credential_in_tx(
    conn: &mut sqlx::PgConnection,
    account_id: Uuid,
    verified: &VerifiedRegistration,
    transports: &[String],
    label: Option<&str>,
) -> Result<StoredCredential, WebAuthnError> {
    let id = Uuid::now_v7();
    let sign_count_i64 = i64::from(verified.sign_count);

    let insert_result = sqlx::query(
        r#"
        INSERT INTO webauthn_credentials (
            id, account_id, credential_id, public_key_cose, sign_count,
            backup_eligible, backup_state, transports, label
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        "#,
    )
    .bind(id)
    .bind(account_id)
    .bind(&verified.credential_id)
    .bind(&verified.public_key_cose)
    .bind(sign_count_i64)
    .bind(verified.backup_eligible)
    .bind(verified.backup_state)
    .bind(transports)
    .bind(label)
    .execute(&mut *conn)
    .await;

    match insert_result {
        Ok(_) => Ok(StoredCredential {
            id,
            account_id,
            credential_id: verified.credential_id.clone(),
            public_key_cose: verified.public_key_cose.clone(),
            sign_count: verified.sign_count,
            backup_eligible: verified.backup_eligible,
            backup_state: verified.backup_state,
            transports: transports.to_vec(),
            label: label.map(str::to_owned),
            revoked_at: None,
        }),
        Err(sqlx::Error::Database(db_err)) if db_err.code().as_deref() == Some("23505") => {
            Err(WebAuthnError::DuplicateCredential)
        }
        Err(err) => Err(WebAuthnError::Database(err.to_string())),
    }
}

/// Stores a newly verified WebAuthn credential (supports adding a 2nd/Nth passkey to an account).
pub async fn store_verified_credential(
    db: &PgPool,
    account_id: Uuid,
    verified: &VerifiedRegistration,
    transports: &[String],
    label: Option<&str>,
) -> Result<StoredCredential, WebAuthnError> {
    let mut conn = db
        .acquire()
        .await
        .map_err(|e| WebAuthnError::Database(e.to_string()))?;
    store_verified_credential_in_tx(&mut conn, account_id, verified, transports, label).await
}

/// Updates `sign_count`, backup flags, and `last_used_at` inside an existing PostgreSQL transaction.
pub async fn update_credential_after_assertion_in_tx(
    conn: &mut sqlx::PgConnection,
    credential_row_id: Uuid,
    verified: &VerifiedAssertion,
) -> Result<(), WebAuthnError> {
    sqlx::query(
        r#"
        UPDATE webauthn_credentials
        SET sign_count = $1,
            backup_eligible = $2,
            backup_state = $3,
            last_used_at = NOW()
        WHERE id = $4
          AND revoked_at IS NULL
        "#,
    )
    .bind(i64::from(verified.new_sign_count))
    .bind(verified.backup_eligible)
    .bind(verified.backup_state)
    .bind(credential_row_id)
    .execute(&mut *conn)
    .await
    .map_err(|e| WebAuthnError::Database(e.to_string()))?;

    Ok(())
}

/// Updates `sign_count`, backup flags, and `last_used_at` after a verified assertion.
pub async fn update_credential_after_assertion(
    db: &PgPool,
    credential_row_id: Uuid,
    verified: &VerifiedAssertion,
) -> Result<(), WebAuthnError> {
    let mut conn = db
        .acquire()
        .await
        .map_err(|e| WebAuthnError::Database(e.to_string()))?;
    update_credential_after_assertion_in_tx(&mut conn, credential_row_id, verified).await
}

/// Revokes a passkey credential on `account_id`, refusing to revoke the last active passkey
/// so an account can never lock itself out (`WebAuthnError::CannotRevokeLastCredential`).
pub async fn revoke_credential(
    db: &PgPool,
    account_id: Uuid,
    credential_row_id: Uuid,
) -> Result<(), WebAuthnError> {
    let mut tx = db
        .begin()
        .await
        .map_err(|e| WebAuthnError::Database(e.to_string()))?;

    let active_ids = sqlx::query_scalar::<_, Uuid>(
        r#"
        SELECT id
        FROM webauthn_credentials
        WHERE account_id = $1
          AND revoked_at IS NULL
        FOR UPDATE
        "#,
    )
    .bind(account_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(|e| WebAuthnError::Database(e.to_string()))?;

    if !active_ids.contains(&credential_row_id) {
        return Err(WebAuthnError::CredentialNotFound);
    }
    if active_ids.len() <= 1 {
        return Err(WebAuthnError::CannotRevokeLastCredential);
    }

    sqlx::query(
        r#"
        UPDATE webauthn_credentials
        SET revoked_at = NOW()
        WHERE id = $1
          AND account_id = $2
          AND revoked_at IS NULL
        "#,
    )
    .bind(credential_row_id)
    .bind(account_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| WebAuthnError::Database(e.to_string()))?;

    tx.commit()
        .await
        .map_err(|e| WebAuthnError::Database(e.to_string()))?;
    Ok(())
}

/// Pin the independently trusted owner key until the command and audit commit.
#[allow(
    clippy::disallowed_methods,
    reason = "runtime query consistent with WebAuthn credential storage"
)]
pub(crate) async fn lock_owner_credential_in_tx(
    conn: &mut sqlx::PgConnection,
    account_id: Uuid,
    credential_id: &str,
    trusted_key: &[u8; 32],
) -> Result<StoredCredential, WebAuthnError> {
    let id = decode_b64_bytes(credential_id)?;
    let row = sqlx::query(
        "SELECT id, account_id, credential_id, public_key_cose, sign_count,
                 backup_eligible, backup_state, transports, label, revoked_at
          FROM webauthn_credentials
          WHERE account_id = $1 AND credential_id = $2 AND revoked_at IS NULL
          FOR UPDATE",
    )
    .bind(account_id)
    .bind(id)
    .fetch_optional(&mut *conn)
    .await
    .map_err(|e| WebAuthnError::Database(e.to_string()))?
    .ok_or(WebAuthnError::CredentialNotFound)?;
    let stored = row_to_stored_credential(row)?;
    let fingerprint: [u8; 32] = Sha256::digest(&stored.public_key_cose).into();
    if &fingerprint != trusted_key {
        return Err(WebAuthnError::CredentialNotFound);
    }
    Ok(stored)
}

/// A command-specific assertion must not satisfy a general session step-up.
pub(crate) async fn verify_owner_assertion_in_tx(
    conn: &mut sqlx::PgConnection,
    config: &WebAuthnConfig,
    stored: &StoredCredential,
    challenge: &str,
    input: &AssertionInput<'_>,
) -> Result<(), WebAuthnError> {
    let verified = verify_assertion(config, challenge, stored, input)?;
    if !verified.user_verified {
        return Err(WebAuthnError::UserVerificationRequired);
    }
    update_credential_after_assertion_in_tx(conn, stored.id, &verified).await
}

fn row_to_stored_credential(row: sqlx::postgres::PgRow) -> Result<StoredCredential, WebAuthnError> {
    let sign_count_i64: i64 = row
        .try_get("sign_count")
        .map_err(|e| WebAuthnError::Database(e.to_string()))?;
    let sign_count = u32::try_from(sign_count_i64)
        .map_err(|_| WebAuthnError::Database("negative or overflowing sign_count".to_string()))?;
    Ok(StoredCredential {
        id: row
            .try_get("id")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?,
        account_id: row
            .try_get("account_id")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?,
        credential_id: row
            .try_get("credential_id")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?,
        public_key_cose: row
            .try_get("public_key_cose")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?,
        sign_count,
        backup_eligible: row
            .try_get("backup_eligible")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?,
        backup_state: row
            .try_get("backup_state")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?,
        transports: row
            .try_get("transports")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?,
        label: row
            .try_get("label")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?,
        revoked_at: row
            .try_get("revoked_at")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?,
    })
}

// ---------------------------------------------------------------------------
// Session-bound passkey step-up freshness (`rox_session_stepups`)
// ---------------------------------------------------------------------------

/// Computes a domain-separated SHA-256 fingerprint for a session credential token.
pub fn session_stepup_fingerprint_for_token(token: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"rox:session-stepup:v1:");
    hasher.update(token.trim().as_bytes());
    hasher.finalize().into()
}

fn extract_bearer_token(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    let (scheme, rest) = trimmed.split_once(char::is_whitespace)?;
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    let token = rest.trim();
    (!token.is_empty()).then_some(token)
}

/// Extracts and hashes the caller's active session credential from `headers` using the
/// active `Environment` and `SessionCookieScope`.
///
/// Precedence mirrors `rox_auth`:
/// 1. `Authorization: Bearer <token>` header
/// 2. `__Host-rox-access-token` cookie (and `rox-access-token` fallback)
/// 3. Legacy domain-scoped access token cookie (`macro-access-token` / `dev-macro-access-token`
///    / `local-macro-access-token` / `access_token`) only when `scope == SessionCookieScope::Domain`.
pub fn session_stepup_fingerprint_with_scope(
    headers: &HeaderMap,
    env: Environment,
    scope: SessionCookieScope,
) -> Option<[u8; 32]> {
    for value in headers.get_all(header::AUTHORIZATION) {
        if let Some(token) = value.to_str().ok().and_then(extract_bearer_token) {
            return Some(session_stepup_fingerprint_for_token(token));
        }
    }

    let legacy_name = legacy_access_token_cookie_name(env);
    let mut host_cookie: Option<String> = None;
    let mut rox_cookie: Option<String> = None;
    let mut legacy_cookie: Option<String> = None;

    for value in headers.get_all(header::COOKIE) {
        let Ok(raw) = value.to_str() else {
            continue;
        };
        for parsed in cookie::Cookie::split_parse_encoded(raw).flatten() {
            let token = parsed.value_trimmed();
            if token.is_empty() {
                continue;
            }
            match parsed.name() {
                name if name == ROX_HOST_ACCESS_TOKEN_COOKIE => {
                    host_cookie = Some(token.to_owned());
                }
                "rox-access-token" => {
                    rox_cookie = Some(token.to_owned());
                }
                name if scope == SessionCookieScope::Domain
                    && (name == legacy_name || name == "access_token") =>
                {
                    legacy_cookie = Some(token.to_owned());
                }
                _ => {}
            }
        }
    }

    host_cookie
        .or(rox_cookie)
        .or(legacy_cookie)
        .map(|token| session_stepup_fingerprint_for_token(&token))
}

/// Extracts and hashes the caller's active session credential from HTTP headers.
pub fn session_stepup_fingerprint(headers: &HeaderMap) -> Option<[u8; 32]> {
    session_stepup_fingerprint_with_scope(
        headers,
        Environment::new_or_prod(),
        SessionCookieScope::from_env(),
    )
}

/// Records or refreshes a session-bound passkey step-up verification in `rox_session_stepups`.
#[allow(
    clippy::disallowed_methods,
    reason = "runtime query for additive rox_session_stepups table"
)]
pub async fn record_session_stepup(
    db: &PgPool,
    session_fingerprint: &[u8; 32],
    account_id: Uuid,
    ttl: Duration,
) -> Result<(), WebAuthnError> {
    let expires_at = Utc::now() + ttl;
    sqlx::query(
        r#"
        INSERT INTO rox_session_stepups (session_fingerprint, account_id, verified_at, expires_at)
        VALUES ($1, $2, NOW(), $3)
        ON CONFLICT (session_fingerprint) DO UPDATE
        SET account_id = EXCLUDED.account_id,
            verified_at = NOW(),
            expires_at = EXCLUDED.expires_at
        "#,
    )
    .bind(session_fingerprint.as_slice())
    .bind(account_id)
    .bind(expires_at)
    .execute(db)
    .await
    .map_err(|e| WebAuthnError::Database(e.to_string()))?;
    Ok(())
}

/// Returns `true` iff `session_fingerprint` has an unexpired passkey step-up bound to `account_id`.
#[allow(
    clippy::disallowed_methods,
    reason = "runtime query for additive rox_session_stepups table"
)]
pub async fn has_fresh_session_stepup(
    db: &PgPool,
    session_fingerprint: &[u8; 32],
    account_id: Uuid,
) -> Result<bool, WebAuthnError> {
    let valid = sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM rox_session_stepups
            WHERE session_fingerprint = $1
              AND account_id = $2
              AND expires_at > NOW()
        )
        "#,
    )
    .bind(session_fingerprint.as_slice())
    .bind(account_id)
    .fetch_one(db)
    .await
    .map_err(|e| WebAuthnError::Database(e.to_string()))?;
    Ok(valid)
}

// ---------------------------------------------------------------------------
// Short-lived pre-passkey registration session custody (T03)
// Holds FusionAuth tokens strictly server-side until WebAuthn succeeds.
// ---------------------------------------------------------------------------

#[derive(serde::Serialize, serde::Deserialize)]
struct SealedAccessEnvelope {
    v: u8,
    attempt_id: Uuid,
    ceremony: String,
    token: String,
}

fn parse_seal_key_material(raw: &str, domain: &str) -> [u8; 32] {
    let trimmed = raw.trim();
    if trimmed.len() == 64 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        let mut out = [0u8; 32];
        let mut ok = true;
        for (idx, chunk) in trimmed.as_bytes().chunks_exact(2).enumerate() {
            let Ok(s) = std::str::from_utf8(chunk) else {
                ok = false;
                break;
            };
            match u8::from_str_radix(s, 16) {
                Ok(byte) => out[idx] = byte,
                Err(_) => {
                    ok = false;
                    break;
                }
            }
        }
        if ok {
            return out;
        }
    }
    if let Ok(decoded) = decode_b64_bytes(trimmed)
        && decoded.len() == 32
    {
        let mut out = [0u8; 32];
        out.copy_from_slice(&decoded);
        return out;
    }
    let mut hasher = Sha256::new();
    hasher.update(domain.as_bytes());
    hasher.update(b":");
    hasher.update(trimmed.as_bytes());
    hasher.finalize().into()
}

fn resolve_registration_seal_key_with_lookup<F>(
    mut lookup: F,
) -> Result<Zeroizing<[u8; 32]>, WebAuthnError>
where
    F: FnMut(&'static str) -> Option<String>,
{
    if let Some(raw) = lookup("ROX_REGISTRATION_SESSION_SEAL_KEY").filter(|v| !v.trim().is_empty())
    {
        return Ok(Zeroizing::new(parse_seal_key_material(
            &raw,
            "rox:reg-session-seal:v1",
        )));
    }
    for fallback_key in ["SESSION_SECRET", "JWT_SECRET", "JWT_SECRET_KEY"] {
        if let Some(raw) = lookup(fallback_key).filter(|v| !v.trim().is_empty()) {
            return Ok(Zeroizing::new(parse_seal_key_material(
                &raw,
                "rox:reg-session-seal:v1",
            )));
        }
    }
    if cfg!(test) {
        let digest: [u8; 32] = Sha256::digest(b"rox:reg-session-seal:test-only:v1").into();
        return Ok(Zeroizing::new(digest));
    }
    Err(WebAuthnError::Database(
        "ROX_REGISTRATION_SESSION_SEAL_KEY (or SESSION_SECRET / JWT_SECRET) must be configured"
            .to_owned(),
    ))
}

fn resolve_registration_seal_key() -> Result<Zeroizing<[u8; 32]>, WebAuthnError> {
    resolve_registration_seal_key_with_lookup(|key| {
        rox_env_var::optional_read_env_var(key).ok().flatten()
    })
}

fn seal_registration_blob(
    key: &[u8; 32],
    token_hash: &[u8; 32],
    field_label: &str,
    plaintext: &[u8],
) -> Result<Vec<u8>, WebAuthnError> {
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|_| WebAuthnError::Database("invalid registration seal key".to_owned()))?;
    let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
    let mut aad = Vec::with_capacity(token_hash.len() + field_label.len() + 1);
    aad.extend_from_slice(token_hash);
    aad.push(b':');
    aad.extend_from_slice(field_label.as_bytes());
    let ciphertext = cipher
        .encrypt(
            &nonce,
            Payload {
                msg: plaintext,
                aad: &aad,
            },
        )
        .map_err(|_| WebAuthnError::Database("failed to seal registration token".to_owned()))?;
    let mut blob = Vec::with_capacity(REG_SESSION_AES_GCM_NONCE_BYTES + ciphertext.len());
    blob.extend_from_slice(nonce.as_ref());
    blob.extend_from_slice(&ciphertext);
    Ok(blob)
}

fn unseal_registration_blob(
    key: &[u8; 32],
    token_hash: &[u8; 32],
    field_label: &str,
    blob: &[u8],
) -> Result<Zeroizing<Vec<u8>>, WebAuthnError> {
    if blob.len() < REG_SESSION_MIN_SEALED_BYTES {
        return Err(WebAuthnError::Database(
            "corrupted sealed registration token".to_owned(),
        ));
    }
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|_| WebAuthnError::Database("invalid registration seal key".to_owned()))?;
    let nonce_bytes: [u8; REG_SESSION_AES_GCM_NONCE_BYTES] = blob
        [..REG_SESSION_AES_GCM_NONCE_BYTES]
        .try_into()
        .map_err(|_| WebAuthnError::Database("invalid sealed token nonce".to_owned()))?;
    let mut aad = Vec::with_capacity(token_hash.len() + field_label.len() + 1);
    aad.extend_from_slice(token_hash);
    aad.push(b':');
    aad.extend_from_slice(field_label.as_bytes());
    let plaintext = cipher
        .decrypt(
            &Nonce::from(nonce_bytes),
            Payload {
                msg: &blob[REG_SESSION_AES_GCM_NONCE_BYTES..],
                aad: &aad,
            },
        )
        .map_err(|_| WebAuthnError::Database("failed to unseal registration token".to_owned()))?;
    Ok(Zeroizing::new(plaintext))
}

fn decode_sealed_access_payload(
    raw: &[u8],
) -> Result<(String, Uuid, ChallengeCeremony), WebAuthnError> {
    if let Ok(env) = serde_json::from_slice::<SealedAccessEnvelope>(raw)
        && env.v == 1
    {
        let ceremony =
            ChallengeCeremony::parse(&env.ceremony).unwrap_or(ChallengeCeremony::Register);
        return Ok((env.token, env.attempt_id, ceremony));
    }
    let token = String::from_utf8(raw.to_vec())
        .map_err(|_| WebAuthnError::Database("invalid utf-8 in sealed access token".to_owned()))?;
    Ok((token, Uuid::nil(), ChallengeCeremony::Register))
}

/// Tokens held server-side while the user completes passkey enrollment or assertion.
#[derive(Clone)]
pub struct HeldRegistrationSession {
    pub attempt_id: Uuid,
    pub account_id: Option<Uuid>,
    pub email: String,
    pub required_ceremony: ChallengeCeremony,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: DateTime<Utc>,
}

impl std::fmt::Debug for HeldRegistrationSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HeldRegistrationSession")
            .field("attempt_id", &self.attempt_id)
            .field("account_id", &self.account_id)
            .field("email", &self.email)
            .field("required_ceremony", &self.required_ceremony)
            .field("expires_at", &self.expires_at)
            .finish_non_exhaustive()
    }
}

/// Server-side custody store for short-lived (`__Host-rox-reg-session`) sessions.
///
/// Keys entries by `SHA256(session_token)` so raw cookie values are never stored
/// in memory or PostgreSQL, enforces a 15-minute TTL, and consumes each session at most once.
///
/// Supports both PostgreSQL-backed multi-replica custody ([`Self::with_pg_pool`])
/// and pure in-memory storage ([`Self::new`]) for unit tests.
#[derive(Default)]
pub struct RegistrationSessionStore {
    entries: Mutex<HashMap<[u8; 32], HeldRegistrationSession>>,
    pg_pool: OnceLock<PgPool>,
}

static GLOBAL_REGISTRATION_SESSION_STORE: OnceLock<RegistrationSessionStore> = OnceLock::new();

impl RegistrationSessionStore {
    /// Process-wide store used by HTTP handlers.
    pub fn global() -> &'static Self {
        GLOBAL_REGISTRATION_SESSION_STORE.get_or_init(RegistrationSessionStore::default)
    }

    /// Creates a pure in-memory store (used by unit tests).
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a PostgreSQL-backed multi-replica registration session store
    /// persisting SHA-256 token digests in `rox_registration_sessions`.
    pub fn with_pg_pool(pool: PgPool) -> Self {
        let pg_pool = OnceLock::new();
        let _ = pg_pool.set(pool);
        Self {
            entries: Mutex::new(HashMap::new()),
            pg_pool,
        }
    }

    /// Installs `store` as the process-wide global store (or attaches its
    /// PostgreSQL pool if `global()` was initialized earlier).
    pub fn install_global(store: RegistrationSessionStore) -> &'static Self {
        if let Some(existing) = GLOBAL_REGISTRATION_SESSION_STORE.get() {
            if let Some(pool) = store.pg_pool.get() {
                let _ = existing.pg_pool.set(pool.clone());
            }
            existing
        } else {
            GLOBAL_REGISTRATION_SESSION_STORE.get_or_init(|| store)
        }
    }

    /// Returns whether this store is backed by PostgreSQL.
    pub fn has_pg_pool(&self) -> bool {
        self.pg_pool.get().is_some()
    }

    fn hash_token(token: &str) -> [u8; 32] {
        Sha256::digest(token.as_bytes()).into()
    }

    /// Holds `access_token` and `refresh_token` server-side for 15 minutes and returns
    /// `(opaque_cookie_token, attempt_id)`.
    pub fn issue(
        &self,
        account_id: Option<Uuid>,
        email: &str,
        required_ceremony: ChallengeCeremony,
        access_token: String,
        refresh_token: String,
    ) -> (String, Uuid) {
        self.issue_at(
            account_id,
            email,
            required_ceremony,
            access_token,
            refresh_token,
            Utc::now(),
        )
    }

    pub fn issue_at(
        &self,
        account_id: Option<Uuid>,
        email: &str,
        required_ceremony: ChallengeCeremony,
        access_token: String,
        refresh_token: String,
        now: DateTime<Utc>,
    ) -> (String, Uuid) {
        let token = generate_challenge_b64();
        let attempt_id = Uuid::now_v7();
        let entry = HeldRegistrationSession {
            attempt_id,
            account_id,
            email: email.trim().to_ascii_lowercase(),
            required_ceremony,
            access_token,
            refresh_token,
            expires_at: now + Duration::seconds(REGISTRATION_SESSION_TTL_SECONDS),
        };
        let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        guard.retain(|_, existing| existing.expires_at > now);
        guard.insert(Self::hash_token(&token), entry);
        (token, attempt_id)
    }

    /// Issues a 15-minute registration session, persisting `SHA256(token)` into
    /// PostgreSQL (`rox_registration_sessions`) when PG-backed so any replica can
    /// validate and single-use consume the session.
    pub async fn issue_async(
        &self,
        account_id: Option<Uuid>,
        email: &str,
        required_ceremony: ChallengeCeremony,
        access_token: String,
        refresh_token: String,
    ) -> Result<(String, Uuid), WebAuthnError> {
        self.issue_async_at(
            account_id,
            email,
            required_ceremony,
            access_token,
            refresh_token,
            Utc::now(),
        )
        .await
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for additive rox_registration_sessions table"
    )]
    pub async fn issue_async_at(
        &self,
        account_id: Option<Uuid>,
        email: &str,
        required_ceremony: ChallengeCeremony,
        access_token: String,
        refresh_token: String,
        now: DateTime<Utc>,
    ) -> Result<(String, Uuid), WebAuthnError> {
        let normalized_email = email.trim().to_ascii_lowercase();
        let resolved_account_id = match (account_id, self.pg_pool.get()) {
            (Some(id), _) => Some(id),
            (None, Some(pool)) => {
                resolve_or_ensure_account_id_for_email(pool, &normalized_email).await?
            }
            (None, None) => None,
        };

        let token = generate_challenge_b64();
        let attempt_id = Uuid::now_v7();
        let expires_at = now + Duration::seconds(REGISTRATION_SESSION_TTL_SECONDS);
        let token_hash = Self::hash_token(&token);

        if let (Some(pool), Some(acct_id)) = (self.pg_pool.get(), resolved_account_id) {
            let seal_key = resolve_registration_seal_key()?;
            let access_envelope = Zeroizing::new(
                serde_json::to_vec(&SealedAccessEnvelope {
                    v: 1,
                    attempt_id,
                    ceremony: required_ceremony.as_str().to_owned(),
                    token: access_token.clone(),
                })
                .map_err(|e| WebAuthnError::Database(e.to_string()))?,
            );
            let held_access_token_enc = seal_registration_blob(
                &seal_key,
                &token_hash,
                "access_token",
                access_envelope.as_slice(),
            )?;
            let held_refresh_token_enc = seal_registration_blob(
                &seal_key,
                &token_hash,
                "refresh_token",
                refresh_token.as_bytes(),
            )?;

            sqlx::query(
                r#"
                INSERT INTO rox_registration_sessions (
                    token_hash, account_id, email, expires_at,
                    held_access_token_enc, held_refresh_token_enc
                )
                VALUES ($1, $2, $3, $4, $5, $6)
                "#,
            )
            .bind(token_hash.as_slice())
            .bind(acct_id)
            .bind(&normalized_email)
            .bind(expires_at)
            .bind(held_access_token_enc.as_slice())
            .bind(held_refresh_token_enc.as_slice())
            .execute(pool)
            .await
            .map_err(|e| WebAuthnError::Database(e.to_string()))?;
        }

        let entry = HeldRegistrationSession {
            attempt_id,
            account_id: resolved_account_id,
            email: normalized_email,
            required_ceremony,
            access_token,
            refresh_token,
            expires_at,
        };
        let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        guard.retain(|_, existing| existing.expires_at > now);
        guard.insert(token_hash, entry);
        Ok((token, attempt_id))
    }

    /// Looks up a non-expired registration session without consuming it.
    pub fn peek(&self, token: &str) -> Option<HeldRegistrationSession> {
        self.peek_at(token, Utc::now())
    }

    /// Alias for [`Self::peek`] that validates a registration session token.
    pub fn validate(&self, token: &str) -> Option<HeldRegistrationSession> {
        self.peek(token)
    }

    pub fn peek_at(&self, token: &str, now: DateTime<Utc>) -> Option<HeldRegistrationSession> {
        let guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        let entry = guard.get(&Self::hash_token(token))?;
        (entry.expires_at > now).then(|| entry.clone())
    }

    /// Looks up a non-expired registration session across replicas without consuming it,
    /// decrypting held tokens from PostgreSQL (`rox_registration_sessions`) when PG-backed.
    pub async fn peek_async(
        &self,
        token: &str,
    ) -> Result<Option<HeldRegistrationSession>, WebAuthnError> {
        self.peek_async_at(token, Utc::now()).await
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for additive rox_registration_sessions table"
    )]
    pub async fn peek_async_at(
        &self,
        token: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<HeldRegistrationSession>, WebAuthnError> {
        let key = Self::hash_token(token);

        let Some(pool) = self.pg_pool.get() else {
            return Ok(self.peek_at(token, now));
        };

        let row = sqlx::query(
            r#"
            SELECT
                account_id,
                email,
                expires_at,
                consumed_at,
                held_access_token_enc,
                held_refresh_token_enc
            FROM rox_registration_sessions
            WHERE token_hash = $1
            "#,
        )
        .bind(key.as_slice())
        .fetch_optional(pool)
        .await
        .map_err(|e| WebAuthnError::Database(e.to_string()))?;

        let Some(row) = row else {
            // Allow pre-account in-memory-only fallback if account_id was None.
            let local = self.peek_at(token, now);
            return Ok(local.filter(|entry| entry.account_id.is_none()));
        };

        let account_id: Uuid = row
            .try_get("account_id")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?;
        let email: String = row
            .try_get("email")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?;
        let expires_at: DateTime<Utc> = row
            .try_get("expires_at")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?;
        let consumed_at: Option<DateTime<Utc>> = row
            .try_get("consumed_at")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?;
        let held_access_enc: Option<Vec<u8>> = row
            .try_get("held_access_token_enc")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?;
        let held_refresh_enc: Option<Vec<u8>> = row
            .try_get("held_refresh_token_enc")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?;

        if consumed_at.is_some() || expires_at <= now {
            let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
            guard.remove(&key);
            return Ok(None);
        }

        if let Some(local) = self.peek_at(token, now) {
            return Ok(Some(local));
        }

        let (Some(access_blob), Some(refresh_blob)) = (held_access_enc, held_refresh_enc) else {
            return Ok(None);
        };
        let seal_key = resolve_registration_seal_key()?;
        let access_raw = unseal_registration_blob(&seal_key, &key, "access_token", &access_blob)?;
        let (access_token, attempt_id, required_ceremony) =
            decode_sealed_access_payload(&access_raw)?;
        let refresh_raw =
            unseal_registration_blob(&seal_key, &key, "refresh_token", &refresh_blob)?;
        let refresh_token = String::from_utf8(refresh_raw.to_vec()).map_err(|_| {
            WebAuthnError::Database("invalid utf-8 in sealed refresh token".to_owned())
        })?;

        Ok(Some(HeldRegistrationSession {
            attempt_id,
            account_id: Some(account_id),
            email,
            required_ceremony,
            access_token,
            refresh_token,
            expires_at,
        }))
    }

    /// Validates a registration session without consuming it, checking PostgreSQL
    /// (`rox_registration_sessions`) when PG-backed so sessions issued on another
    /// replica are recognized and consumed/expired sessions are rejected.
    pub async fn validate_async(
        &self,
        token: &str,
    ) -> Result<Option<HeldRegistrationSession>, WebAuthnError> {
        self.peek_async(token).await
    }

    pub async fn validate_async_at(
        &self,
        token: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<HeldRegistrationSession>, WebAuthnError> {
        self.peek_async_at(token, now).await
    }

    /// Atomically consumes a registration session after passkey verification succeeds.
    ///
    /// Verifies expiry, email, ceremony, and (when provided) `attempt_id`.
    pub fn consume(
        &self,
        token: &str,
        email: &str,
        attempt_id: Option<Uuid>,
        ceremony: ChallengeCeremony,
    ) -> Result<HeldRegistrationSession, WebAuthnError> {
        self.consume_at(token, email, attempt_id, ceremony, Utc::now())
    }

    pub fn consume_at(
        &self,
        token: &str,
        email: &str,
        attempt_id: Option<Uuid>,
        ceremony: ChallengeCeremony,
        now: DateTime<Utc>,
    ) -> Result<HeldRegistrationSession, WebAuthnError> {
        let key = Self::hash_token(token);
        let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        let Some(existing) = guard.get(&key) else {
            return Err(WebAuthnError::RegistrationSessionNotFoundOrExpired);
        };
        if existing.expires_at <= now {
            guard.remove(&key);
            return Err(WebAuthnError::RegistrationSessionNotFoundOrExpired);
        }
        let normalized_email = email.trim().to_ascii_lowercase();
        if existing.email != normalized_email || existing.required_ceremony != ceremony {
            return Err(WebAuthnError::RegistrationSessionMismatch);
        }
        if let Some(expected_attempt) = attempt_id
            && existing.attempt_id != expected_attempt
        {
            return Err(WebAuthnError::RegistrationSessionMismatch);
        }
        let consumed = guard
            .remove(&key)
            .ok_or(WebAuthnError::RegistrationSessionNotFoundOrExpired)?;
        Ok(consumed)
    }

    /// Atomically consumes a registration session across replicas using PostgreSQL
    /// (`rox_registration_sessions`) when PG-backed, or in-memory when standalone.
    pub async fn consume_async(
        &self,
        token: &str,
        email: &str,
        attempt_id: Option<Uuid>,
        ceremony: ChallengeCeremony,
    ) -> Result<HeldRegistrationSession, WebAuthnError> {
        self.consume_async_at(token, email, attempt_id, ceremony, Utc::now())
            .await
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for additive rox_registration_sessions table"
    )]
    pub async fn consume_async_at(
        &self,
        token: &str,
        email: &str,
        attempt_id: Option<Uuid>,
        ceremony: ChallengeCeremony,
        now: DateTime<Utc>,
    ) -> Result<HeldRegistrationSession, WebAuthnError> {
        let Some(pool) = self.pg_pool.get() else {
            return self.consume_at(token, email, attempt_id, ceremony, now);
        };

        let key = Self::hash_token(token);
        let normalized_email = email.trim().to_ascii_lowercase();

        let row = sqlx::query(
            r#"
            SELECT
                account_id,
                email,
                expires_at,
                consumed_at,
                held_access_token_enc,
                held_refresh_token_enc
            FROM rox_registration_sessions
            WHERE token_hash = $1
            "#,
        )
        .bind(key.as_slice())
        .fetch_optional(pool)
        .await
        .map_err(|e| WebAuthnError::Database(e.to_string()))?;

        let Some(row) = row else {
            // Only fall back to local memory if this entry had no account_id (not PG-persisted).
            let has_unlinked_local = {
                let guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
                guard.get(&key).is_some_and(|e| e.account_id.is_none())
            };
            if has_unlinked_local {
                return self.consume_at(token, email, attempt_id, ceremony, now);
            }
            return Err(WebAuthnError::RegistrationSessionNotFoundOrExpired);
        };

        let pg_account_id: Uuid = row
            .try_get("account_id")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?;
        let pg_email: String = row
            .try_get("email")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?;
        let pg_expires_at: DateTime<Utc> = row
            .try_get("expires_at")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?;
        let pg_consumed_at: Option<DateTime<Utc>> = row
            .try_get("consumed_at")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?;
        let held_access_enc: Option<Vec<u8>> = row
            .try_get("held_access_token_enc")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?;
        let held_refresh_enc: Option<Vec<u8>> = row
            .try_get("held_refresh_token_enc")
            .map_err(|e| WebAuthnError::Database(e.to_string()))?;

        if pg_consumed_at.is_some() || pg_expires_at <= now {
            let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
            guard.remove(&key);
            return Err(WebAuthnError::RegistrationSessionNotFoundOrExpired);
        }

        if pg_email.trim().to_ascii_lowercase() != normalized_email {
            return Err(WebAuthnError::RegistrationSessionMismatch);
        }

        let local_snapshot = {
            let guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
            guard.get(&key).cloned()
        };

        let (resolved_access, resolved_refresh, resolved_attempt_id, resolved_ceremony) =
            if let (Some(access_blob), Some(refresh_blob)) = (held_access_enc, held_refresh_enc) {
                let seal_key = resolve_registration_seal_key()?;
                let access_raw =
                    unseal_registration_blob(&seal_key, &key, "access_token", &access_blob)?;
                let (access_token, stored_attempt_id, stored_ceremony) =
                    decode_sealed_access_payload(&access_raw)?;
                let refresh_raw =
                    unseal_registration_blob(&seal_key, &key, "refresh_token", &refresh_blob)?;
                let refresh_token = String::from_utf8(refresh_raw.to_vec()).map_err(|_| {
                    WebAuthnError::Database("invalid utf-8 in sealed refresh token".to_owned())
                })?;
                (
                    access_token,
                    refresh_token,
                    stored_attempt_id,
                    stored_ceremony,
                )
            } else if let Some(local) = local_snapshot.as_ref() {
                (
                    local.access_token.clone(),
                    local.refresh_token.clone(),
                    local.attempt_id,
                    local.required_ceremony,
                )
            } else {
                return Err(WebAuthnError::RegistrationSessionNotFoundOrExpired);
            };

        if resolved_ceremony != ceremony {
            return Err(WebAuthnError::RegistrationSessionMismatch);
        }
        if let Some(expected_attempt) = attempt_id
            && !resolved_attempt_id.is_nil()
            && resolved_attempt_id != expected_attempt
        {
            return Err(WebAuthnError::RegistrationSessionMismatch);
        }

        let update = sqlx::query(
            r#"
            UPDATE rox_registration_sessions
            SET consumed_at = $2,
                held_access_token_enc = NULL,
                held_refresh_token_enc = NULL
            WHERE token_hash = $1
              AND consumed_at IS NULL
              AND expires_at > $2
            "#,
        )
        .bind(key.as_slice())
        .bind(now)
        .execute(pool)
        .await
        .map_err(|e| WebAuthnError::Database(e.to_string()))?;

        if update.rows_affected() != 1 {
            let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
            guard.remove(&key);
            return Err(WebAuthnError::RegistrationSessionNotFoundOrExpired);
        }

        {
            let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
            guard.remove(&key);
        }

        Ok(HeldRegistrationSession {
            attempt_id: if resolved_attempt_id.is_nil() {
                attempt_id.unwrap_or_else(Uuid::nil)
            } else {
                resolved_attempt_id
            },
            account_id: Some(pg_account_id),
            email: pg_email,
            required_ceremony: resolved_ceremony,
            access_token: resolved_access,
            refresh_token: resolved_refresh,
            expires_at: pg_expires_at,
        })
    }
}

/// Pure in-memory WebAuthn repository mirroring the PostgreSQL invariants for deterministic
/// unit tests (multi-key management, last-key revocation guard, challenge binding & replay).
#[derive(Default)]
pub struct InMemoryWebAuthnStore {
    challenges: Vec<StoredChallenge>,
    credentials: Vec<StoredCredential>,
}

impl InMemoryWebAuthnStore {
    pub fn create_challenge_at(
        &mut self,
        attempt_id: Uuid,
        account_id: Option<Uuid>,
        email: &str,
        ceremony: ChallengeCeremony,
        now: DateTime<Utc>,
        ttl: Duration,
    ) -> StoredChallenge {
        let challenge = StoredChallenge {
            id: Uuid::now_v7(),
            attempt_id,
            account_id,
            email: email.trim().to_ascii_lowercase(),
            ceremony,
            challenge_b64: generate_challenge_b64(),
            expires_at: now + ttl,
            consumed_at: None,
        };
        self.challenges.push(challenge.clone());
        challenge
    }

    pub fn consume_challenge_at(
        &mut self,
        attempt_id: Option<Uuid>,
        email: &str,
        ceremony: ChallengeCeremony,
        now: DateTime<Utc>,
    ) -> Result<StoredChallenge, WebAuthnError> {
        let normalized_email = email.trim().to_ascii_lowercase();
        let candidate = self.challenges.iter_mut().rev().find(|c| {
            c.email == normalized_email
                && c.ceremony == ceremony
                && c.consumed_at.is_none()
                && c.expires_at > now
                && attempt_id.is_none_or(|id| c.attempt_id == id)
        });
        let Some(challenge) = candidate else {
            return Err(WebAuthnError::ChallengeNotFoundOrExpired);
        };
        challenge.consumed_at = Some(now);
        Ok(challenge.clone())
    }

    pub fn add_credential(
        &mut self,
        account_id: Uuid,
        verified: &VerifiedRegistration,
        label: Option<&str>,
    ) -> Result<StoredCredential, WebAuthnError> {
        if self
            .credentials
            .iter()
            .any(|c| c.credential_id == verified.credential_id)
        {
            return Err(WebAuthnError::DuplicateCredential);
        }
        let stored = StoredCredential {
            id: Uuid::now_v7(),
            account_id,
            credential_id: verified.credential_id.clone(),
            public_key_cose: verified.public_key_cose.clone(),
            sign_count: verified.sign_count,
            backup_eligible: verified.backup_eligible,
            backup_state: verified.backup_state,
            transports: Vec::new(),
            label: label.map(str::to_owned),
            revoked_at: None,
        };
        self.credentials.push(stored.clone());
        Ok(stored)
    }

    pub fn active_credentials(&self, account_id: Uuid) -> Vec<StoredCredential> {
        self.credentials
            .iter()
            .filter(|c| c.account_id == account_id && c.revoked_at.is_none())
            .cloned()
            .collect()
    }

    pub fn update_after_assertion(
        &mut self,
        credential_row_id: Uuid,
        verified: &VerifiedAssertion,
    ) -> Result<(), WebAuthnError> {
        let cred = self
            .credentials
            .iter_mut()
            .find(|c| c.id == credential_row_id && c.revoked_at.is_none())
            .ok_or(WebAuthnError::CredentialNotFound)?;
        cred.sign_count = verified.new_sign_count;
        cred.backup_eligible = verified.backup_eligible;
        cred.backup_state = verified.backup_state;
        Ok(())
    }

    pub fn revoke_credential_at(
        &mut self,
        account_id: Uuid,
        credential_row_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<(), WebAuthnError> {
        let active_count = self
            .credentials
            .iter()
            .filter(|c| c.account_id == account_id && c.revoked_at.is_none())
            .count();
        let exists = self.credentials.iter().any(|c| {
            c.account_id == account_id && c.id == credential_row_id && c.revoked_at.is_none()
        });
        if !exists {
            return Err(WebAuthnError::CredentialNotFound);
        }
        if active_count <= 1 {
            return Err(WebAuthnError::CannotRevokeLastCredential);
        }
        if let Some(cred) = self
            .credentials
            .iter_mut()
            .find(|c| c.account_id == account_id && c.id == credential_row_id)
        {
            cred.revoked_at = Some(now);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use p256::ecdsa::SigningKey as P256SigningKey;
    use p256::ecdsa::signature::Signer as _;
    use rsa::RsaPrivateKey;
    use rsa::pkcs1v15::SigningKey as RsaSigningKey;
    use rsa::signature::SignatureEncoding as _;
    use rsa::traits::PublicKeyParts as _;

    // Minimal deterministic CBOR encoder for test fixtures.
    fn encode_cbor_uint(out: &mut Vec<u8>, major: u8, val: u64) {
        let prefix = major << 5;
        if val < 24 {
            out.push(prefix | (val as u8));
        } else if val <= u64::from(u8::MAX) {
            out.push(prefix | 24);
            out.push(val as u8);
        } else if val <= u64::from(u16::MAX) {
            out.push(prefix | 25);
            out.extend_from_slice(&(val as u16).to_be_bytes());
        } else if val <= u64::from(u32::MAX) {
            out.push(prefix | 26);
            out.extend_from_slice(&(val as u32).to_be_bytes());
        } else {
            out.push(prefix | 27);
            out.extend_from_slice(&val.to_be_bytes());
        }
    }

    fn encode_cbor_int(out: &mut Vec<u8>, val: i64) {
        if val >= 0 {
            encode_cbor_uint(out, 0, val as u64);
        } else {
            encode_cbor_uint(out, 1, (-1i128 - i128::from(val)) as u64);
        }
    }

    fn encode_cbor_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
        encode_cbor_uint(out, 2, bytes.len() as u64);
        out.extend_from_slice(bytes);
    }

    fn encode_cbor_text(out: &mut Vec<u8>, text: &str) {
        encode_cbor_uint(out, 3, text.len() as u64);
        out.extend_from_slice(text.as_bytes());
    }

    fn build_es256_cose_key(signing_key: &P256SigningKey) -> Vec<u8> {
        let point = signing_key.verifying_key().to_encoded_point(false);
        let x = point.x().expect("uncompressed point x");
        let y = point.y().expect("uncompressed point y");
        let mut out = Vec::new();
        encode_cbor_uint(&mut out, 5, 5); // map(5)
        encode_cbor_int(&mut out, 1);
        encode_cbor_int(&mut out, 2); // kty = EC2
        encode_cbor_int(&mut out, 3);
        encode_cbor_int(&mut out, -7); // alg = ES256
        encode_cbor_int(&mut out, -1);
        encode_cbor_int(&mut out, 1); // crv = P-256
        encode_cbor_int(&mut out, -2);
        encode_cbor_bytes(&mut out, x.as_slice());
        encode_cbor_int(&mut out, -3);
        encode_cbor_bytes(&mut out, y.as_slice());
        out
    }

    fn build_rs256_cose_key(private_key: &RsaPrivateKey) -> Vec<u8> {
        let pub_key = private_key.to_public_key();
        let n_bytes = pub_key.n().to_bytes_be();
        let e_bytes = pub_key.e().to_bytes_be();
        let mut out = Vec::new();
        encode_cbor_uint(&mut out, 5, 4); // map(4)
        encode_cbor_int(&mut out, 1);
        encode_cbor_int(&mut out, 3); // kty = RSA
        encode_cbor_int(&mut out, 3);
        encode_cbor_int(&mut out, -257); // alg = RS256
        encode_cbor_int(&mut out, -1);
        encode_cbor_bytes(&mut out, &n_bytes);
        encode_cbor_int(&mut out, -2);
        encode_cbor_bytes(&mut out, &e_bytes);
        out
    }

    fn build_registration_auth_data(
        rp_id: &str,
        flags: u8,
        sign_count: u32,
        credential_id: &[u8],
        cose_key: &[u8],
    ) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&Sha256::digest(rp_id.as_bytes()));
        out.push(flags);
        out.extend_from_slice(&sign_count.to_be_bytes());
        if (flags & FLAG_AT) != 0 {
            out.extend_from_slice(&[0x11u8; 16]); // aaguid
            out.extend_from_slice(&(credential_id.len() as u16).to_be_bytes());
            out.extend_from_slice(credential_id);
            out.extend_from_slice(cose_key);
        }
        out
    }

    fn build_attestation_object_b64(auth_data: &[u8]) -> String {
        let mut out = Vec::new();
        encode_cbor_uint(&mut out, 5, 3); // map(3)
        encode_cbor_text(&mut out, "fmt");
        encode_cbor_text(&mut out, "none");
        encode_cbor_text(&mut out, "attStmt");
        encode_cbor_uint(&mut out, 5, 0); // empty map
        encode_cbor_text(&mut out, "authData");
        encode_cbor_bytes(&mut out, auth_data);
        URL_SAFE_NO_PAD.encode(out)
    }

    fn build_assertion_auth_data(rp_id: &str, flags: u8, sign_count: u32) -> Vec<u8> {
        let mut out = Vec::with_capacity(37);
        out.extend_from_slice(&Sha256::digest(rp_id.as_bytes()));
        out.push(flags);
        out.extend_from_slice(&sign_count.to_be_bytes());
        out
    }

    fn build_client_data_b64(kind: &str, challenge: &str, origin: &str) -> (String, Vec<u8>) {
        let raw = serde_json::json!({
            "type": kind,
            "challenge": challenge,
            "origin": origin,
            "crossOrigin": false,
        })
        .to_string()
        .into_bytes();
        (URL_SAFE_NO_PAD.encode(&raw), raw)
    }

    fn sign_es256_assertion(
        signing_key: &P256SigningKey,
        auth_data: &[u8],
        client_data_raw: &[u8],
    ) -> String {
        let mut payload = Vec::with_capacity(auth_data.len() + 32);
        payload.extend_from_slice(auth_data);
        payload.extend_from_slice(&Sha256::digest(client_data_raw));
        let sig: P256Signature = signing_key.sign(&payload);
        URL_SAFE_NO_PAD.encode(sig.to_der().as_bytes())
    }

    fn test_p256_key(seed: u8) -> P256SigningKey {
        let mut secret = [seed; 32];
        secret[0] = seed.max(1);
        P256SigningKey::from_slice(&secret).expect("valid P-256 scalar")
    }

    #[test]
    fn t04_es256_registration_and_assertion_positive_and_negative_matrix() {
        let config = WebAuthnConfig::new("app.rox.one", "https://app.rox.one");
        let signing_key = test_p256_key(7);
        let cose_key = build_es256_cose_key(&signing_key);
        let cred_id = b"cred-es256-hardware-1";
        let cred_id_b64 = URL_SAFE_NO_PAD.encode(cred_id);

        // 1. Positive registration (non-synced key with initial sign_count = 1).
        let reg_challenge = generate_challenge_b64();
        let (reg_cd_b64, _) =
            build_client_data_b64("webauthn.create", &reg_challenge, "https://app.rox.one");
        let reg_auth_data = build_registration_auth_data(
            "app.rox.one",
            FLAG_UP | FLAG_UV | FLAG_AT,
            1,
            cred_id,
            &cose_key,
        );
        let attestation_b64 = build_attestation_object_b64(&reg_auth_data);

        let verified_reg = verify_registration(
            &config,
            &reg_challenge,
            &RegistrationInput {
                credential_id: Some(&cred_id_b64),
                client_data_json: &reg_cd_b64,
                attestation_object: &attestation_b64,
            },
        )
        .expect("valid ES256 registration must succeed");

        assert_eq!(verified_reg.credential_id, cred_id);
        assert_eq!(verified_reg.public_key_cose, cose_key);
        assert_eq!(verified_reg.sign_count, 1);
        assert!(!verified_reg.backup_eligible);
        assert!(!verified_reg.backup_state);

        let mut stored = StoredCredential {
            id: Uuid::now_v7(),
            account_id: Uuid::now_v7(),
            credential_id: verified_reg.credential_id.clone(),
            public_key_cose: verified_reg.public_key_cose.clone(),
            sign_count: verified_reg.sign_count,
            backup_eligible: verified_reg.backup_eligible,
            backup_state: verified_reg.backup_state,
            transports: vec!["internal".into()],
            label: Some("MacBook Touch ID".into()),
            revoked_at: None,
        };

        // 2. Positive assertion with real ECDSA DER signature and strictly increasing sign_count.
        let assert_challenge = generate_challenge_b64();
        let (assert_cd_b64, assert_cd_raw) =
            build_client_data_b64("webauthn.get", &assert_challenge, "https://app.rox.one");
        let assert_auth_data = build_assertion_auth_data("app.rox.one", FLAG_UP | FLAG_UV, 2);
        let assert_auth_b64 = URL_SAFE_NO_PAD.encode(&assert_auth_data);
        let assert_sig_b64 = sign_es256_assertion(&signing_key, &assert_auth_data, &assert_cd_raw);

        let verified_assert = verify_assertion(
            &config,
            &assert_challenge,
            &stored,
            &AssertionInput {
                credential_id: &cred_id_b64,
                client_data_json: &assert_cd_b64,
                authenticator_data: &assert_auth_b64,
                signature: &assert_sig_b64,
            },
        )
        .expect("valid ES256 assertion must succeed");
        assert_eq!(verified_assert.new_sign_count, 2);
        stored.sign_count = verified_assert.new_sign_count;

        // 3. Negative: invalid signature (signed by wrong key).
        let wrong_key = test_p256_key(42);
        let bad_sig_b64 = sign_es256_assertion(&wrong_key, &assert_auth_data, &assert_cd_raw);
        assert_eq!(
            verify_assertion(
                &config,
                &assert_challenge,
                &stored,
                &AssertionInput {
                    credential_id: &cred_id_b64,
                    client_data_json: &assert_cd_b64,
                    authenticator_data: &URL_SAFE_NO_PAD.encode(build_assertion_auth_data(
                        "app.rox.one",
                        FLAG_UP,
                        3
                    )),
                    signature: &bad_sig_b64,
                },
            ),
            Err(WebAuthnError::InvalidSignature)
        );

        // 4. Negative: spoofed origin.
        let (evil_origin_cd_b64, evil_origin_cd_raw) =
            build_client_data_b64("webauthn.get", &assert_challenge, "https://evil.rox.one");
        let auth3 = build_assertion_auth_data("app.rox.one", FLAG_UP, 3);
        let sig_evil_origin = sign_es256_assertion(&signing_key, &auth3, &evil_origin_cd_raw);
        assert!(matches!(
            verify_assertion(
                &config,
                &assert_challenge,
                &stored,
                &AssertionInput {
                    credential_id: &cred_id_b64,
                    client_data_json: &evil_origin_cd_b64,
                    authenticator_data: &URL_SAFE_NO_PAD.encode(&auth3),
                    signature: &sig_evil_origin,
                },
            ),
            Err(WebAuthnError::OriginMismatch { .. })
        ));

        // 5. Negative: spoofed rpIdHash.
        let wrong_rp_auth = build_assertion_auth_data("evil.rox.one", FLAG_UP, 3);
        let sig_wrong_rp = sign_es256_assertion(&signing_key, &wrong_rp_auth, &assert_cd_raw);
        assert_eq!(
            verify_assertion(
                &config,
                &assert_challenge,
                &stored,
                &AssertionInput {
                    credential_id: &cred_id_b64,
                    client_data_json: &assert_cd_b64,
                    authenticator_data: &URL_SAFE_NO_PAD.encode(&wrong_rp_auth),
                    signature: &sig_wrong_rp,
                },
            ),
            Err(WebAuthnError::RpIdHashMismatch)
        );

        // 6. Negative: wrong clientDataJSON type (webauthn.create passed to assertion).
        let (wrong_type_cd_b64, wrong_type_cd_raw) =
            build_client_data_b64("webauthn.create", &assert_challenge, "https://app.rox.one");
        let sig_wrong_type = sign_es256_assertion(&signing_key, &auth3, &wrong_type_cd_raw);
        assert_eq!(
            verify_assertion(
                &config,
                &assert_challenge,
                &stored,
                &AssertionInput {
                    credential_id: &cred_id_b64,
                    client_data_json: &wrong_type_cd_b64,
                    authenticator_data: &URL_SAFE_NO_PAD.encode(&auth3),
                    signature: &sig_wrong_type,
                },
            ),
            Err(WebAuthnError::UnexpectedClientDataType {
                expected: "webauthn.get",
                actual: "webauthn.create".to_string(),
            })
        );

        // 7. Negative: UP flag cleared (0x00).
        let no_up_auth = build_assertion_auth_data("app.rox.one", 0x00, 3);
        let sig_no_up = sign_es256_assertion(&signing_key, &no_up_auth, &assert_cd_raw);
        assert_eq!(
            verify_assertion(
                &config,
                &assert_challenge,
                &stored,
                &AssertionInput {
                    credential_id: &cred_id_b64,
                    client_data_json: &assert_cd_b64,
                    authenticator_data: &URL_SAFE_NO_PAD.encode(&no_up_auth),
                    signature: &sig_no_up,
                },
            ),
            Err(WebAuthnError::UserPresenceRequired)
        );

        // 8. Negative: cloned authenticator sign_count regression (stored=2, received=2 and received=1).
        for cloned_count in [2u32, 1u32, 0u32] {
            let cloned_auth = build_assertion_auth_data("app.rox.one", FLAG_UP, cloned_count);
            let cloned_sig = sign_es256_assertion(&signing_key, &cloned_auth, &assert_cd_raw);
            assert_eq!(
                verify_assertion(
                    &config,
                    &assert_challenge,
                    &stored,
                    &AssertionInput {
                        credential_id: &cred_id_b64,
                        client_data_json: &assert_cd_b64,
                        authenticator_data: &URL_SAFE_NO_PAD.encode(&cloned_auth),
                        signature: &cloned_sig,
                    },
                ),
                Err(WebAuthnError::SignCountRegression {
                    stored: 2,
                    received: cloned_count,
                })
            );
        }

        // 9. Negative: mismatched challenge.
        let sig_ok = sign_es256_assertion(&signing_key, &auth3, &assert_cd_raw);
        assert_eq!(
            verify_assertion(
                &config,
                "different-challenge",
                &stored,
                &AssertionInput {
                    credential_id: &cred_id_b64,
                    client_data_json: &assert_cd_b64,
                    authenticator_data: &URL_SAFE_NO_PAD.encode(&auth3),
                    signature: &sig_ok,
                },
            ),
            Err(WebAuthnError::ChallengeMismatch)
        );
    }

    #[test]
    fn t04_synced_passkey_with_be_bs_allows_zero_sign_count() {
        let config = WebAuthnConfig::new("app.rox.one", "https://app.rox.one");
        let signing_key = test_p256_key(19);
        let cose_key = build_es256_cose_key(&signing_key);
        let cred_id = b"cred-synced-icloud";
        let cred_id_b64 = URL_SAFE_NO_PAD.encode(cred_id);

        let reg_challenge = generate_challenge_b64();
        let (reg_cd_b64, _) =
            build_client_data_b64("webauthn.create", &reg_challenge, "https://app.rox.one");
        let reg_auth = build_registration_auth_data(
            "app.rox.one",
            FLAG_UP | FLAG_UV | FLAG_BE | FLAG_BS | FLAG_AT,
            0,
            cred_id,
            &cose_key,
        );
        let reg = verify_registration(
            &config,
            &reg_challenge,
            &RegistrationInput {
                credential_id: Some(&cred_id_b64),
                client_data_json: &reg_cd_b64,
                attestation_object: &build_attestation_object_b64(&reg_auth),
            },
        )
        .expect("synced passkey registration");
        assert!(reg.backup_eligible);
        assert!(reg.backup_state);
        assert_eq!(reg.sign_count, 0);

        let stored = StoredCredential {
            id: Uuid::now_v7(),
            account_id: Uuid::now_v7(),
            credential_id: reg.credential_id,
            public_key_cose: reg.public_key_cose,
            sign_count: 0,
            backup_eligible: true,
            backup_state: true,
            transports: Vec::new(),
            label: None,
            revoked_at: None,
        };

        let assert_challenge = generate_challenge_b64();
        let (cd_b64, cd_raw) =
            build_client_data_b64("webauthn.get", &assert_challenge, "https://app.rox.one");
        let auth = build_assertion_auth_data("app.rox.one", FLAG_UP | FLAG_BE | FLAG_BS, 0);
        let sig = sign_es256_assertion(&signing_key, &auth, &cd_raw);

        let verified = verify_assertion(
            &config,
            &assert_challenge,
            &stored,
            &AssertionInput {
                credential_id: &cred_id_b64,
                client_data_json: &cd_b64,
                authenticator_data: &URL_SAFE_NO_PAD.encode(&auth),
                signature: &sig,
            },
        )
        .expect("synced passkey with sign_count=0 must verify");
        assert_eq!(verified.new_sign_count, 0);
        assert!(verified.backup_eligible);
        assert!(verified.backup_state);
    }

    #[test]
    fn t04_rs256_registration_and_assertion_verify_cryptographically() {
        let config = WebAuthnConfig::new("app.rox.one", "https://app.rox.one");
        let rsa_priv =
            RsaPrivateKey::new(&mut rsa::rand_core::OsRng, 2048).expect("generate 2048-bit RSA");
        let cose_key = build_rs256_cose_key(&rsa_priv);
        let cred_id = b"cred-rs256-1";
        let cred_id_b64 = URL_SAFE_NO_PAD.encode(cred_id);

        let reg_challenge = generate_challenge_b64();
        let (reg_cd_b64, _) =
            build_client_data_b64("webauthn.create", &reg_challenge, "https://app.rox.one");
        let reg_auth =
            build_registration_auth_data("app.rox.one", FLAG_UP | FLAG_AT, 0, cred_id, &cose_key);
        let reg = verify_registration(
            &config,
            &reg_challenge,
            &RegistrationInput {
                credential_id: Some(&cred_id_b64),
                client_data_json: &reg_cd_b64,
                attestation_object: &build_attestation_object_b64(&reg_auth),
            },
        )
        .expect("RS256 registration");

        let stored = StoredCredential {
            id: Uuid::now_v7(),
            account_id: Uuid::now_v7(),
            credential_id: reg.credential_id,
            public_key_cose: reg.public_key_cose,
            sign_count: 0,
            backup_eligible: false,
            backup_state: false,
            transports: Vec::new(),
            label: None,
            revoked_at: None,
        };

        let assert_challenge = generate_challenge_b64();
        let (cd_b64, cd_raw) =
            build_client_data_b64("webauthn.get", &assert_challenge, "https://app.rox.one");
        let auth = build_assertion_auth_data("app.rox.one", FLAG_UP, 1);
        let mut payload = Vec::with_capacity(auth.len() + 32);
        payload.extend_from_slice(&auth);
        payload.extend_from_slice(&Sha256::digest(&cd_raw));
        let signer = RsaSigningKey::<Sha256>::new(rsa_priv);
        let sig: RsaSignature = rsa::signature::Signer::sign(&signer, &payload);
        let sig_b64 = URL_SAFE_NO_PAD.encode(sig.to_bytes());

        let verified = verify_assertion(
            &config,
            &assert_challenge,
            &stored,
            &AssertionInput {
                credential_id: &cred_id_b64,
                client_data_json: &cd_b64,
                authenticator_data: &URL_SAFE_NO_PAD.encode(&auth),
                signature: &sig_b64,
            },
        )
        .expect("RS256 assertion");
        assert_eq!(verified.new_sign_count, 1);
    }

    #[test]
    fn t03_t04_challenge_expiry_attempt_binding_replay_and_last_key_revocation() {
        let mut store = InMemoryWebAuthnStore::default();
        let account_id = Uuid::now_v7();
        let attempt_a = Uuid::now_v7();
        let attempt_b = Uuid::now_v7();
        let t0 = Utc::now();

        // Issue challenge bound to attempt_a.
        let ch = store.create_challenge_at(
            attempt_a,
            Some(account_id),
            "alice@example.com",
            ChallengeCeremony::Assert,
            t0,
            Duration::seconds(300),
        );

        // Wrong attempt_id (another session/attempt) is rejected.
        assert_eq!(
            store.consume_challenge_at(
                Some(attempt_b),
                "alice@example.com",
                ChallengeCeremony::Assert,
                t0 + Duration::seconds(10),
            ),
            Err(WebAuthnError::ChallengeNotFoundOrExpired)
        );

        // Wrong ceremony is rejected.
        assert_eq!(
            store.consume_challenge_at(
                Some(attempt_a),
                "alice@example.com",
                ChallengeCeremony::Register,
                t0 + Duration::seconds(10),
            ),
            Err(WebAuthnError::ChallengeNotFoundOrExpired)
        );

        // Expired challenge is rejected.
        assert_eq!(
            store.consume_challenge_at(
                Some(attempt_a),
                "alice@example.com",
                ChallengeCeremony::Assert,
                t0 + Duration::seconds(301),
            ),
            Err(WebAuthnError::ChallengeNotFoundOrExpired)
        );

        // First valid consumption succeeds.
        let consumed = store
            .consume_challenge_at(
                Some(attempt_a),
                "alice@example.com",
                ChallengeCeremony::Assert,
                t0 + Duration::seconds(15),
            )
            .expect("first consume succeeds");
        assert_eq!(consumed.challenge_b64, ch.challenge_b64);

        // Replay of the same challenge is rejected.
        assert_eq!(
            store.consume_challenge_at(
                Some(attempt_a),
                "alice@example.com",
                ChallengeCeremony::Assert,
                t0 + Duration::seconds(16),
            ),
            Err(WebAuthnError::ChallengeNotFoundOrExpired)
        );

        // Multi-key lifecycle: add first key, forbid revoking last key, add second key, revoke first, forbid revoking second.
        let config = WebAuthnConfig::new("app.rox.one", "https://app.rox.one");
        let make_reg = |seed: u8, id: &[u8]| {
            let sk = test_p256_key(seed);
            let cose = build_es256_cose_key(&sk);
            let c = generate_challenge_b64();
            let (cd, _) = build_client_data_b64("webauthn.create", &c, "https://app.rox.one");
            let ad = build_registration_auth_data("app.rox.one", FLAG_UP | FLAG_AT, 0, id, &cose);
            verify_registration(
                &config,
                &c,
                &RegistrationInput {
                    credential_id: None,
                    client_data_json: &cd,
                    attestation_object: &build_attestation_object_b64(&ad),
                },
            )
            .unwrap()
        };

        let key1 = store
            .add_credential(account_id, &make_reg(11, b"k1"), Some("Phone"))
            .expect("add key 1");
        assert_eq!(
            store.revoke_credential_at(account_id, key1.id, t0),
            Err(WebAuthnError::CannotRevokeLastCredential)
        );

        let key2 = store
            .add_credential(account_id, &make_reg(12, b"k2"), Some("Laptop"))
            .expect("add key 2");
        assert_eq!(store.active_credentials(account_id).len(), 2);

        store
            .revoke_credential_at(account_id, key1.id, t0)
            .expect("revoking first key when second exists must succeed");
        assert_eq!(store.active_credentials(account_id).len(), 1);

        assert_eq!(
            store.revoke_credential_at(account_id, key2.id, t0),
            Err(WebAuthnError::CannotRevokeLastCredential)
        );
    }

    #[test]
    fn t03_registration_session_custody_ttl_and_single_use() {
        let store = RegistrationSessionStore::new();
        let account_id = Uuid::now_v7();
        let t0 = Utc::now();

        let (token, attempt_id) = store.issue_at(
            Some(account_id),
            "NewUser@Example.com",
            ChallengeCeremony::Register,
            "held-access-jwt".to_string(),
            "held-refresh-jwt".to_string(),
            t0,
        );

        // Wrong ceremony or email cannot release held tokens.
        assert_eq!(
            store
                .consume_at(
                    &token,
                    "newuser@example.com",
                    Some(attempt_id),
                    ChallengeCeremony::Assert,
                    t0 + Duration::minutes(1),
                )
                .unwrap_err(),
            WebAuthnError::RegistrationSessionMismatch
        );
        assert_eq!(
            store
                .consume_at(
                    &token,
                    "other@example.com",
                    Some(attempt_id),
                    ChallengeCeremony::Register,
                    t0 + Duration::minutes(1),
                )
                .unwrap_err(),
            WebAuthnError::RegistrationSessionMismatch
        );

        // Expired after 15 minutes.
        let (expiring_token, expiring_attempt) = store.issue_at(
            Some(account_id),
            "late@example.com",
            ChallengeCeremony::Register,
            "a".to_string(),
            "r".to_string(),
            t0,
        );
        assert_eq!(
            store
                .consume_at(
                    &expiring_token,
                    "late@example.com",
                    Some(expiring_attempt),
                    ChallengeCeremony::Register,
                    t0 + Duration::minutes(16),
                )
                .unwrap_err(),
            WebAuthnError::RegistrationSessionNotFoundOrExpired
        );

        // Valid single-use consumption releases tokens once, then replay fails.
        let held = store
            .consume_at(
                &token,
                "newuser@example.com",
                Some(attempt_id),
                ChallengeCeremony::Register,
                t0 + Duration::minutes(5),
            )
            .expect("valid registration session consumes once");
        assert_eq!(held.access_token, "held-access-jwt");
        assert_eq!(held.refresh_token, "held-refresh-jwt");

        assert_eq!(
            store
                .consume_at(
                    &token,
                    "newuser@example.com",
                    Some(attempt_id),
                    ChallengeCeremony::Register,
                    t0 + Duration::minutes(6),
                )
                .unwrap_err(),
            WebAuthnError::RegistrationSessionNotFoundOrExpired
        );
    }

    #[tokio::test]
    #[allow(
        clippy::disallowed_methods,
        reason = "integration test reads DATABASE_URL and uses runtime sqlx queries for additive rox_registration_sessions table"
    )]
    async fn m4_pg_registration_session_store_persists_sha256_and_consumes_once_across_replicas() {
        let Ok(database_url) = std::env::var("DATABASE_URL") else {
            return;
        };
        let pool = PgPool::connect(&database_url)
            .await
            .expect("connect to test PostgreSQL");

        let account_id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO accounts (id, status, plan_tier) VALUES ($1, 'pending', 'rox_pilot')",
        )
        .bind(account_id)
        .execute(&pool)
        .await
        .expect("insert pending test account");

        let replica_a = RegistrationSessionStore::with_pg_pool(pool.clone());
        let replica_b = RegistrationSessionStore::with_pg_pool(pool.clone());
        let t0 = Utc::now();

        let (token, attempt_id) = replica_a
            .issue_async_at(
                Some(account_id),
                "MultiReplica@Example.com",
                ChallengeCeremony::Register,
                "held-access-jwt".to_owned(),
                "held-refresh-jwt".to_owned(),
                t0,
            )
            .await
            .expect("replica A issues PG-backed registration session");

        // Verify PostgreSQL stores SHA-256(token), never the raw token.
        let expected_hash: [u8; 32] = Sha256::digest(token.as_bytes()).into();
        let stored_hash: Vec<u8> = sqlx::query_scalar(
            "SELECT token_hash FROM rox_registration_sessions WHERE account_id = $1",
        )
        .bind(account_id)
        .fetch_one(&pool)
        .await
        .expect("session row persisted in PostgreSQL");
        assert_eq!(stored_hash.as_slice(), expected_hash.as_slice());
        assert_ne!(stored_hash.as_slice(), token.as_bytes());

        // Replica B (completely separate instance) validates the session before expiry.
        let validated = replica_b
            .validate_async_at(&token, t0 + Duration::minutes(1))
            .await
            .expect("replica B validates")
            .expect("session active on replica B");
        assert_eq!(validated.account_id, Some(account_id));
        assert_eq!(validated.email, "multireplica@example.com");

        // Replica B rejects validation after expiry.
        assert!(
            replica_b
                .validate_async_at(&token, t0 + Duration::minutes(16))
                .await
                .expect("expired check succeeds")
                .is_none()
        );

        // Wrong email does not consume the session.
        assert_eq!(
            replica_b
                .consume_async_at(
                    &token,
                    "wrong@example.com",
                    Some(attempt_id),
                    ChallengeCeremony::Register,
                    t0 + Duration::minutes(2),
                )
                .await
                .unwrap_err(),
            WebAuthnError::RegistrationSessionMismatch
        );

        // Replica B consumes the session atomically once.
        let consumed = replica_b
            .consume_async_at(
                &token,
                "multireplica@example.com",
                Some(attempt_id),
                ChallengeCeremony::Register,
                t0 + Duration::minutes(2),
            )
            .await
            .expect("replica B consumes once");
        assert_eq!(consumed.account_id, Some(account_id));
        assert_eq!(consumed.email, "multireplica@example.com");

        // Replay on either Replica A or Replica B fails.
        assert_eq!(
            replica_a
                .consume_async_at(
                    &token,
                    "multireplica@example.com",
                    Some(attempt_id),
                    ChallengeCeremony::Register,
                    t0 + Duration::minutes(3),
                )
                .await
                .unwrap_err(),
            WebAuthnError::RegistrationSessionNotFoundOrExpired
        );
        assert!(
            replica_a
                .validate_async_at(&token, t0 + Duration::minutes(3))
                .await
                .expect("post-consume validate")
                .is_none()
        );

        // Cleanup test fixtures.
        sqlx::query("DELETE FROM rox_registration_sessions WHERE account_id = $1")
            .bind(account_id)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("DELETE FROM accounts WHERE id = $1")
            .bind(account_id)
            .execute(&pool)
            .await
            .unwrap();
    }

    #[tokio::test]
    #[allow(
        clippy::disallowed_methods,
        reason = "integration test reads DATABASE_URL and uses runtime sqlx queries for rox_registration_sessions"
    )]
    async fn p1_1_replica_b_peeks_and_consumes_decrypted_held_tokens_once() {
        let Ok(database_url) = std::env::var("DATABASE_URL") else {
            return;
        };
        let pool = PgPool::connect(&database_url)
            .await
            .expect("connect to test PostgreSQL");

        let account_id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO accounts (id, status, plan_tier) VALUES ($1, 'pending', 'rox_pilot')",
        )
        .bind(account_id)
        .execute(&pool)
        .await
        .expect("insert pending test account");

        let replica_a = RegistrationSessionStore::with_pg_pool(pool.clone());
        let replica_b = RegistrationSessionStore::with_pg_pool(pool.clone());

        let access_secret = "jwt.access.held.across.replicas.secret-value";
        let refresh_secret = "jwt.refresh.held.across.replicas.secret-value";

        let (token, attempt_id) = replica_a
            .issue_async(
                Some(account_id),
                "CrossReplica@Example.com",
                ChallengeCeremony::Register,
                access_secret.to_owned(),
                refresh_secret.to_owned(),
            )
            .await
            .expect("replica A issues registration session with sealed held tokens");

        // Verify PostgreSQL holds ciphertext only (never plaintext tokens).
        let row = sqlx::query(
            "SELECT held_access_token_enc, held_refresh_token_enc FROM rox_registration_sessions WHERE account_id = $1",
        )
        .bind(account_id)
        .fetch_one(&pool)
        .await
        .expect("row exists in PostgreSQL");
        let access_enc: Vec<u8> = row
            .try_get("held_access_token_enc")
            .expect("held_access_token_enc present");
        let refresh_enc: Vec<u8> = row
            .try_get("held_refresh_token_enc")
            .expect("held_refresh_token_enc present");
        assert!(access_enc.len() >= REG_SESSION_MIN_SEALED_BYTES);
        assert!(refresh_enc.len() >= REG_SESSION_MIN_SEALED_BYTES);
        assert!(
            !String::from_utf8_lossy(&access_enc).contains(access_secret),
            "access token must be encrypted at rest in PostgreSQL"
        );
        assert!(
            !String::from_utf8_lossy(&refresh_enc).contains(refresh_secret),
            "refresh token must be encrypted at rest in PostgreSQL"
        );

        // Replica B peeks without consuming and retrieves exact attempt_id, ceremony, and held tokens.
        let peeked = replica_b
            .peek_async(&token)
            .await
            .expect("replica B peek_async succeeds")
            .expect("session visible on replica B");
        assert_eq!(peeked.account_id, Some(account_id));
        assert_eq!(peeked.attempt_id, attempt_id);
        assert_eq!(peeked.required_ceremony, ChallengeCeremony::Register);
        assert_eq!(peeked.access_token, access_secret);
        assert_eq!(peeked.refresh_token, refresh_secret);

        // Wrong attempt_id or wrong ceremony on Replica B is rejected without consuming.
        assert_eq!(
            replica_b
                .consume_async(
                    &token,
                    "crossreplica@example.com",
                    Some(Uuid::now_v7()),
                    ChallengeCeremony::Register,
                )
                .await
                .unwrap_err(),
            WebAuthnError::RegistrationSessionMismatch
        );
        assert_eq!(
            replica_b
                .consume_async(
                    &token,
                    "crossreplica@example.com",
                    Some(attempt_id),
                    ChallengeCeremony::Assert,
                )
                .await
                .unwrap_err(),
            WebAuthnError::RegistrationSessionMismatch
        );

        // Replica B consumes once and recovers exact held tokens.
        let consumed = replica_b
            .consume_async(
                &token,
                "crossreplica@example.com",
                Some(attempt_id),
                ChallengeCeremony::Register,
            )
            .await
            .expect("replica B consumes once");
        assert_eq!(consumed.attempt_id, attempt_id);
        assert_eq!(consumed.access_token, access_secret);
        assert_eq!(consumed.refresh_token, refresh_secret);

        // Consuming scrubs ciphertext at rest and blocks replay on both replicas.
        let scrubbed_access: Option<Vec<u8>> = sqlx::query_scalar(
            "SELECT held_access_token_enc FROM rox_registration_sessions WHERE account_id = $1",
        )
        .bind(account_id)
        .fetch_one(&pool)
        .await
        .expect("query scrubbed row");
        assert!(scrubbed_access.is_none());

        assert_eq!(
            replica_b
                .consume_async(
                    &token,
                    "crossreplica@example.com",
                    Some(attempt_id),
                    ChallengeCeremony::Register,
                )
                .await
                .unwrap_err(),
            WebAuthnError::RegistrationSessionNotFoundOrExpired
        );
        assert!(
            replica_a
                .peek_async(&token)
                .await
                .expect("post-consume peek")
                .is_none()
        );

        // Cleanup.
        sqlx::query("DELETE FROM rox_registration_sessions WHERE account_id = $1")
            .bind(account_id)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("DELETE FROM accounts WHERE id = $1")
            .bind(account_id)
            .execute(&pool)
            .await
            .unwrap();
    }

    #[test]
    fn p1_2_session_stepup_fingerprint_matches_bearer_and_cookie_scope() {
        let mut bearer_headers = HeaderMap::new();
        bearer_headers.insert(
            header::AUTHORIZATION,
            "Bearer tok-bearer-1".parse().unwrap(),
        );
        assert_eq!(
            session_stepup_fingerprint_with_scope(
                &bearer_headers,
                Environment::Production,
                SessionCookieScope::HostOnly,
            ),
            Some(session_stepup_fingerprint_for_token("tok-bearer-1"))
        );

        let mut host_cookie_headers = HeaderMap::new();
        host_cookie_headers.insert(
            header::COOKIE,
            "macro-access-token=legacy-tok; __Host-rox-access-token=host-tok"
                .parse()
                .unwrap(),
        );
        assert_eq!(
            session_stepup_fingerprint_with_scope(
                &host_cookie_headers,
                Environment::Production,
                SessionCookieScope::HostOnly,
            ),
            Some(session_stepup_fingerprint_for_token("host-tok"))
        );
        assert_eq!(
            session_stepup_fingerprint_with_scope(
                &host_cookie_headers,
                Environment::Production,
                SessionCookieScope::Domain,
            ),
            Some(session_stepup_fingerprint_for_token("host-tok"))
        );

        let mut legacy_only_headers = HeaderMap::new();
        legacy_only_headers.insert(
            header::COOKIE,
            "macro-access-token=legacy-only-tok".parse().unwrap(),
        );
        assert!(
            session_stepup_fingerprint_with_scope(
                &legacy_only_headers,
                Environment::Production,
                SessionCookieScope::HostOnly,
            )
            .is_none(),
            "HostOnly mode must ignore legacy domain cookies"
        );
        assert_eq!(
            session_stepup_fingerprint_with_scope(
                &legacy_only_headers,
                Environment::Production,
                SessionCookieScope::Domain,
            ),
            Some(session_stepup_fingerprint_for_token("legacy-only-tok"))
        );
    }

    #[tokio::test]
    #[allow(
        clippy::disallowed_methods,
        reason = "integration test reads DATABASE_URL and uses runtime sqlx queries for rox_session_stepups"
    )]
    async fn p1_2_pg_session_stepup_is_scoped_to_session_fingerprint_account_and_ttl() {
        let Ok(database_url) = std::env::var("DATABASE_URL") else {
            return;
        };
        let pool = PgPool::connect(&database_url)
            .await
            .expect("connect to test PostgreSQL");

        let account_a = Uuid::now_v7();
        let account_b = Uuid::now_v7();
        for acct in [account_a, account_b] {
            sqlx::query(
                "INSERT INTO accounts (id, status, plan_tier) VALUES ($1, 'active', 'rox_pilot')",
            )
            .bind(acct)
            .execute(&pool)
            .await
            .expect("insert test account");
        }

        let fp_session_a = session_stepup_fingerprint_for_token(&format!("sess-a-{account_a}"));
        let fp_session_b = session_stepup_fingerprint_for_token(&format!("sess-b-{account_a}"));
        let fp_expired = session_stepup_fingerprint_for_token(&format!("sess-exp-{account_a}"));

        record_session_stepup(
            &pool,
            &fp_session_a,
            account_a,
            Duration::seconds(SESSION_STEPUP_TTL_SECONDS),
        )
        .await
        .expect("record fresh stepup");
        record_session_stepup(&pool, &fp_expired, account_a, Duration::seconds(-5))
            .await
            .expect("record expired stepup");

        assert!(
            has_fresh_session_stepup(&pool, &fp_session_a, account_a)
                .await
                .unwrap()
        );
        assert!(
            !has_fresh_session_stepup(&pool, &fp_session_b, account_a)
                .await
                .unwrap(),
            "different session on same account must not inherit step-up"
        );
        assert!(
            !has_fresh_session_stepup(&pool, &fp_session_a, account_b)
                .await
                .unwrap(),
            "step-up for account A must not satisfy account B"
        );
        assert!(
            !has_fresh_session_stepup(&pool, &fp_expired, account_a)
                .await
                .unwrap(),
            "expired step-up must be rejected"
        );

        sqlx::query("DELETE FROM rox_session_stepups WHERE account_id IN ($1, $2)")
            .bind(account_a)
            .bind(account_b)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("DELETE FROM accounts WHERE id IN ($1, $2)")
            .bind(account_a)
            .bind(account_b)
            .execute(&pool)
            .await
            .unwrap();
    }
}

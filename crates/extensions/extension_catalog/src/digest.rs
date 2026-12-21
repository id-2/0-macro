//! SHA-256 digests, the canonical file list and the content hash of a release.
//!
//! Content hash: one line per regular file, sorted by path bytes,
//! `<path> NUL <size in decimal> NUL <sha256 hex> LF`. The wire form is `sha256:` plus the
//! SHA-256 of that list. It does not depend on the archive container.

use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::CatalogError;

/// 64 lower-case hex digits of a SHA-256.
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "String", into = "String")]
pub struct Sha256Hex(String);

impl Sha256Hex {
    /// SHA-256 of `bytes`.
    pub fn digest(bytes: &[u8]) -> Self {
        Self(hex::encode(Sha256::digest(bytes)))
    }

    /// The 64 hex digits.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Sha256Hex {
    type Error = CatalogError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        let is_hex = value.len() == 64
            && value
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));

        if is_hex {
            Ok(Self(value))
        } else {
            Err(CatalogError::SchemaInvalid(format!(
                "`{value}` is not 64 lower-case hex digits"
            )))
        }
    }
}

impl From<Sha256Hex> for String {
    fn from(value: Sha256Hex) -> Self {
        value.0
    }
}

impl fmt::Display for Sha256Hex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// `sha256:` plus the SHA-256 of the canonical file list.
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "String", into = "String")]
pub struct ContentHash(Sha256Hex);

const CONTENT_HASH_PREFIX: &str = "sha256:";

impl ContentHash {
    /// The all-zero hash that marks a release record or index entry nobody has packed yet.
    /// `check` reports it, a non-test index refuses it, and the enable gate never matches it.
    pub fn placeholder() -> Self {
        Self(Sha256Hex("0".repeat(64)))
    }

    /// True for the all-zero placeholder.
    pub fn is_placeholder(&self) -> bool {
        self.0.as_str().bytes().all(|b| b == b'0')
    }

    /// Content hash of a file list. The list must already be sorted by path bytes.
    pub fn of_files(files: &[FileEntry]) -> Self {
        Self(Sha256Hex::digest(&canonical_file_list(files)))
    }

    /// The digest part without the prefix.
    pub fn digest_hex(&self) -> &Sha256Hex {
        &self.0
    }
}

impl TryFrom<String> for ContentHash {
    type Error = CatalogError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        let Some(hex_part) = value.strip_prefix(CONTENT_HASH_PREFIX) else {
            return Err(CatalogError::SchemaInvalid(format!(
                "content hash `{value}` lacks the `{CONTENT_HASH_PREFIX}` prefix"
            )));
        };

        Ok(Self(Sha256Hex::try_from(hex_part.to_owned())?))
    }
}

impl From<ContentHash> for String {
    fn from(value: ContentHash) -> Self {
        format!("{CONTENT_HASH_PREFIX}{}", value.0)
    }
}

impl fmt::Display for ContentHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{CONTENT_HASH_PREFIX}{}", self.0)
    }
}

/// One regular file of a release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FileEntry {
    /// Path inside the release, starting with `web/`, `server/` or `locale/`.
    pub path: String,
    /// Size in bytes.
    pub size: u64,
    /// SHA-256 of the file bytes.
    pub sha256: Sha256Hex,
}

/// The bytes the content hash covers.
pub fn canonical_file_list(files: &[FileEntry]) -> Vec<u8> {
    let mut list = Vec::new();

    for file in files {
        list.extend_from_slice(file.path.as_bytes());
        list.push(0);
        list.extend_from_slice(file.size.to_string().as_bytes());
        list.push(0);
        list.extend_from_slice(file.sha256.as_str().as_bytes());
        list.push(b'\n');
    }

    list
}

/// SHA-256 of the sorted permission identifiers joined with a line feed. A client detects
/// widening with one comparison.
pub fn permissions_sha256(permissions: &[String]) -> Sha256Hex {
    let mut sorted = permissions.to_vec();
    sorted.sort();
    sorted.dedup();

    Sha256Hex::digest(sorted.join("\n").as_bytes())
}

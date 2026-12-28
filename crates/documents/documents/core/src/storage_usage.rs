//! Counting stored uploads towards their owner's storage.

/// The stored object an upload created: one version of a document.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StoredVersion {
    /// A `DocumentInstance` id.
    Instance(i64),
    /// A `DocumentBom` id: a Word upload.
    Bom(i64),
}

impl StoredVersion {
    /// The stored name of the version's id sequence.
    pub fn kind(self) -> &'static str {
        match self {
            Self::Instance(_) => "instance",
            Self::Bom(_) => "bom",
        }
    }

    /// The version id.
    pub fn id(self) -> i64 {
        match self {
            Self::Instance(id) | Self::Bom(id) => id,
        }
    }
}

/// Records how many bytes each stored upload takes.
pub trait StorageUsageRepo: Send + Sync {
    /// The repository's error.
    type Err: Into<anyhow::Error> + Send;

    /// Counts a stored version towards the account that owns the document, and
    /// says whether anything changed. Counting it again replaces its size.
    ///
    /// Only a person's documents count. The bytes are given back when the
    /// document is deleted for good, not when it goes to the trash.
    fn record_stored_version(
        &self,
        document_id: &str,
        version: StoredVersion,
        size_bytes: i64,
    ) -> impl Future<Output = Result<bool, Self::Err>> + Send;
}

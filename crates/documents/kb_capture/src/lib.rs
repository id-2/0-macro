#![deny(missing_docs)]
//! Multi-source knowledge capture, Web Clipper readable article extraction,
//! and in-place local directory indexing for Rox Knowledge Base.

#[cfg(feature = "connectors")]
pub mod clipper;
#[cfg(feature = "connectors")]
pub mod connectors;
pub mod local_index;
pub mod models;
#[cfg(feature = "connectors")]
pub mod ssrf;
#[cfg(feature = "watch")]
pub mod watcher;

pub use local_index::{
    IndexedLocalFile, LocalFolderIndex, LocalIndexConfig, LocalIndexDelta, LocalIndexDeltaKind,
    LocalIndexScanReport, LocalIndexSnapshot, rescan_directory,
};
pub use models::{
    CaptureSourceKind, CapturedKnowledgeItem, ClippedArticle, KbCaptureError,
    deduplicate_captured_items, sha256_hex,
};

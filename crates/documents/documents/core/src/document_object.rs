//! Document objects: blocks of a document registered under a stable id, so a
//! block can be linked to and opened on its own wherever it lives.
//!
//! The registry is the one source of where an object is; the document's
//! content keeps only the block's node id.

#[cfg(test)]
mod test;

use crate::models::DocumentError;

/// The longest node id, in characters. The database enforces it too.
pub const MAX_NODE_ID_CHARS: usize = 64;

/// What kind of block an object is. The list is closed.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    utoipa::ToSchema,
    strum::EnumString,
    strum::IntoStaticStr,
    strum::EnumIter,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum DocumentObjectKind {
    /// A paragraph or other text block.
    Paragraph,
    /// A heading and the section under it.
    Heading,
    /// An item of a list.
    ListItem,
    /// A task or checkbox item.
    Task,
    /// A quote.
    Quote,
    /// An image or file.
    File,
    /// A table.
    Table,
    /// A row of an embedded database.
    DatabaseRow,
}

impl DocumentObjectKind {
    /// The name stored in the database.
    pub fn as_str(self) -> &'static str {
        self.into()
    }

    /// The kind stored under this name, if any.
    pub fn from_stored(name: &str) -> Option<Self> {
        name.parse().ok()
    }
}

/// A block's id inside its document's content: the editor's node id.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NodeId(String);

/// Why a node id was rejected.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("A block id is 1 to {MAX_NODE_ID_CHARS} letters, digits, \"_\" or \"-\".")]
pub struct NodeIdError;

impl NodeId {
    /// Validate a node id from a request.
    pub fn parse(id: &str) -> Result<Self, NodeIdError> {
        let valid = (1..=MAX_NODE_ID_CHARS).contains(&id.len())
            && id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-');
        if valid {
            Ok(Self(id.to_owned()))
        } else {
            Err(NodeIdError)
        }
    }

    /// A node id already validated when it was stored.
    pub fn from_stored(id: String) -> Self {
        Self(id)
    }

    /// The node id text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<NodeIdError> for DocumentError {
    fn from(error: NodeIdError) -> Self {
        Self::BadRequest(error.to_string())
    }
}

/// A registered block and where it lives now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentObject {
    /// The object's stable id.
    pub id: uuid::Uuid,
    /// The document that holds the block.
    pub document_id: String,
    /// The block's id inside that document.
    pub node_id: NodeId,
    /// What kind of block it is.
    pub kind: DocumentObjectKind,
}

/// Where document objects are registered.
// `async_trait` keeps the port object-safe: the router holds it as
// `Arc<dyn DocumentObjectRegistry>`.
#[async_trait::async_trait]
pub trait DocumentObjectRegistry: Send + Sync + 'static {
    /// Register the block `node_id` of `document_id` as an object of `kind`,
    /// or, when it already is one, set its kind and return it with its
    /// existing id.
    async fn register(
        &self,
        document_id: &str,
        node_id: &NodeId,
        kind: DocumentObjectKind,
    ) -> Result<DocumentObject, DocumentError>;

    /// The object with this id and where it lives now, if it exists.
    async fn get(&self, id: uuid::Uuid) -> Result<Option<DocumentObject>, DocumentError>;

    /// Record that block `node_id` of `from_document_id` now lives in
    /// `to_document_id` as `to_node_id`, the id it committed with there: its
    /// object keeps its id, kind and permanent link and now resolves to the
    /// new document. The editor gives each attached block of a document its
    /// own id, so an object the new document registered under `to_node_id`
    /// named a block that is gone; it is removed. `None` when the block was
    /// never registered, so nothing moves.
    async fn relocate(
        &self,
        from_document_id: &str,
        node_id: &NodeId,
        to_document_id: &str,
        to_node_id: &NodeId,
    ) -> Result<Option<DocumentObject>, DocumentError>;
}

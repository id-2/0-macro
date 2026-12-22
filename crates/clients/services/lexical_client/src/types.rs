use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkdownNode {
    pub node_id: String,
    // this is the human readable stuff
    pub content: String,
    // this is the json repr
    pub raw_content: String,
    // H1, em , code etc
    pub r#type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CognitionResponseData {
    pub data: Vec<MarkdownNode>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GenericNode {
    /// Lexical node id
    pub node_id: String,
    /// Content
    pub content: String,
    /// h1, em, code, etc
    pub tag: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum NewMdNode {
    Generic(GenericNode),
    StaticImage { url: String },
    DssImage { id: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CognitionV2ResponseData {
    pub data: Vec<NewMdNode>,
}

/// One node of a document, as the lexical service's `/cognition` parse
/// returns it.
#[derive(Debug, serde::Deserialize, serde::Serialize, Clone)]
pub struct MarkdownParseResult {
    /// Lexical node id
    pub node_id: String,
    /// The node's searchable text
    pub content: String,
    /// The node's serialized Lexical JSON
    pub raw_content: String,
    /// The node's blocks, itself included, that carry tags or fields;
    /// `None` when the lexical service does not list them.
    pub blocks: Option<Vec<PropertyBlock>>,
}

/// A block of a document with its tag and field records as the editor
/// stores them: `blockTag-…` and `blockField-…` keys whose values are JSON
/// `[position, value]` pairs.
#[derive(Debug, serde::Deserialize, serde::Serialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PropertyBlock {
    /// Lexical node id
    pub node_id: String,
    /// The editor node type (`listitem`, `paragraph`, …)
    #[serde(rename = "type")]
    pub kind: String,
    /// The block's own text
    pub text: String,
    /// The block's records by key
    pub records: std::collections::BTreeMap<String, String>,
}

//! Read-only policy gate for `rox.connector.tencent-docs` (D29, CONTRACT §20).
//!
//! Tool classification comes STRICTLY from the manifest `remoteMcp` allowlist:
//! - Tools in `REMOTE_MCP_READ_TOOLS` are classified as `ToolClass::Read`.
//! - Tools in `REMOTE_MCP_WRITE_TOOLS` are classified as `ToolClass::Write`.
//! - Any tool absent from both lists is `ToolClass::Unknown` (treated as write / blocked).
//! - Remote server `readOnlyHint` annotations are IGNORED for policy decisions
//!   and surfaced in diagnostics only.

use serde::{Deserialize, Serialize};

use super::PackageError;

/// Fixed remote MCP connection slug matching `rox-extension.json` `remoteMcp[0].connection`.
pub const REMOTE_MCP_CONNECTION: &str = "tencent-docs";

/// Fixed official Tencent Docs MCP endpoint.
pub const TENCENT_DOCS_MCP_URL: &str = "https://docs.qq.com/openapi/mcp";

/// Read-only allowlist matching `rox-extension.json` `remoteMcp[0].readTools`.
pub const REMOTE_MCP_READ_TOOLS: &[&str] =
    &["sheet.get", "sheet.list_rows", "doc.get", "doc.search"];

/// Write allowlist matching `rox-extension.json` `remoteMcp[0].writeTools` (disjoint from `readTools`).
pub const REMOTE_MCP_WRITE_TOOLS: &[&str] = &["sheet.update", "doc.update"];

/// Configured access mode for Tencent Docs. Default is `ReadOnly`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AccessMode {
    #[default]
    ReadOnly,
    ReadWrite,
}

impl AccessMode {
    pub fn parse(raw: Option<&str>) -> Self {
        match raw.map(str::trim) {
            Some("read-write") => Self::ReadWrite,
            _ => Self::ReadOnly,
        }
    }
}

/// Classification of a remote Tencent Docs MCP tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolClass {
    Read,
    Write,
    Unknown,
}

/// Classify a tool strictly against the manifest `remoteMcp` allowlists.
pub fn classify_tool(tool_name: &str) -> ToolClass {
    if REMOTE_MCP_READ_TOOLS.contains(&tool_name) {
        ToolClass::Read
    } else if REMOTE_MCP_WRITE_TOOLS.contains(&tool_name) {
        ToolClass::Write
    } else {
        ToolClass::Unknown
    }
}

/// Enforce read-only / write policy BEFORE any byte leaves the host.
///
/// Rules (CONTRACT §20):
/// 1. `ToolClass::Read` is permitted in both `ReadOnly` and `ReadWrite` modes.
/// 2. `ToolClass::Write` in `ReadOnly` mode fails immediately with `tencent-docs/read-only`.
/// 3. `ToolClass::Write` in `ReadWrite` mode requires explicit user click / owner confirmation
///    (`from_user_click == true`), never an autonomous agent call.
/// 4. `ToolClass::Unknown` is ALWAYS rejected with `tencent-docs/unknown-tool`.
pub fn enforce_tool_policy(
    mode: AccessMode,
    tool_name: &str,
    from_user_click: bool,
) -> Result<(), PackageError> {
    match classify_tool(tool_name) {
        ToolClass::Read => Ok(()),
        ToolClass::Write => match mode {
            AccessMode::ReadOnly => Err(PackageError::new(
                "tencent-docs/read-only",
                format!("read-only mode blocked write tool {tool_name} before any API call"),
            )),
            AccessMode::ReadWrite => {
                if from_user_click {
                    Ok(())
                } else {
                    Err(PackageError::new(
                        "permission_denied",
                        format!("write tool {tool_name} requires explicit owner confirmation"),
                    ))
                }
            }
        },
        ToolClass::Unknown => Err(PackageError::new(
            "tencent-docs/unknown-tool",
            format!("tool {tool_name} is not in the manifest remoteMcp allowlist"),
        )),
    }
}

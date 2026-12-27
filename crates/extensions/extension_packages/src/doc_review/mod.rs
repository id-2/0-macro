//! Server module of `rox.doc-review` (0.1.0).
//!
//! Multi-format document review threads supporting `.md`, `.pdf`, `.docx`,
//! `.pptx`, `.xlsx`, and `.html` anchors, reply/resolve/reopen workflows with
//! optimistic revision guards, structured markdown/JSON exports, and safe
//! comment-bundle import validation.

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;

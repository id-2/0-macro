//! Shared `roxd` executor adapters for Batch 5D packages:
//! - `files` path-confinement & audit adapter (B11 `rox.machine-files`, B12 `rox.workspace-editor`)
//! - `worktree` single ref-counted provider registry & Git runner (D06 `rox.git-worktrees` + D07 `rox.gitlab-merge-requests`)
//! - `secrets` opaque server-side secret vault for `secrets.use` (D07 `rox.gitlab-merge-requests`)
//! - `lease` executor lease token with `(lease_id, generation)` and local TTL enforcement.

pub mod files;
mod impls;
pub mod lease;
pub mod secrets;
pub mod worktree;

pub use impls::*;

//! Typed identifiers. Every id the host mints is a UUIDv7 created in code.
//!
//! Install, profile, team, operation, package and plan digest ids are the lifecycle's
//! (`crate::domain::models`); this module re-exports them and owns only the authority ids.

pub use crate::domain::models::{InstallId, OperationId, PackageId, PlanDigest, ProfileId, TeamId};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// One grant row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct GrantId(pub Uuid);

impl GrantId {
    /// Mint a new grant id.
    #[must_use]
    pub fn generate() -> Self {
        Self(Uuid::now_v7())
    }
}

/// One consent row: a person approved one plan digest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ConsentId(pub Uuid);

impl ConsentId {
    /// Mint a new consent id.
    #[must_use]
    pub fn generate() -> Self {
        Self(Uuid::now_v7())
    }
}

/// One lease row. The lease id is the only fence: every command and every store update names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct LeaseId(pub Uuid);

impl LeaseId {
    /// Mint a new lease id.
    #[must_use]
    pub fn generate() -> Self {
        Self(Uuid::now_v7())
    }
}

/// One call decision, for audit correlation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DecisionId(pub Uuid);

impl DecisionId {
    /// Mint a new decision id.
    #[must_use]
    pub fn generate() -> Self {
        Self(Uuid::now_v7())
    }
}

//! Executor lease tokens `(lease_id, generation)` with local TTL enforcement.

use super::{ExecutorError, ExecutorErrorCode};
use serde::{Deserialize, Serialize};

/// A host-issued executor lease bound to `(profile_id, install_id, machine_id)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutorLease {
    pub lease_id: String,
    pub generation: u64,
    pub profile_id: String,
    pub install_id: String,
    pub machine_id: String,
    pub expires_at_ms: u64,
    pub revoked: bool,
}

impl ExecutorLease {
    /// Checks lease liveness against `(expected_profile, expected_generation, now_ms)`.
    pub fn check_active(
        &self,
        expected_profile: &str,
        expected_generation: u64,
        now_ms: u64,
    ) -> Result<(), ExecutorError> {
        if self.profile_id != expected_profile {
            return Err(ExecutorError::new(
                ExecutorErrorCode::NotFound,
                "lease does not belong to this profile",
            ));
        }
        if self.revoked || self.generation != expected_generation || now_ms >= self.expires_at_ms {
            return Err(ExecutorError::new(
                ExecutorErrorCode::GrantRevoked,
                "executor lease is revoked or expired",
            ));
        }
        Ok(())
    }
}

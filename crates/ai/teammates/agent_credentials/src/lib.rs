//! Validated bootstrap credentials shared by agent provisioning, git and gateways.
#![deny(missing_docs)]

mod api_key;
mod clone_token;
mod repo_token;
pub mod rollout;

pub use api_key::AgentApiKey;
pub use clone_token::CloneToken;
pub use repo_token::{RepoToken, RepoTokenHash};
pub use rollout::{AgentCreators, FakeAgentCreators, agent_teammates_enabled};

<<<<<<< HEAD
/// The rollout key for agent teammates, evaluated per user wherever an agent
/// teammate surface is served. A product capability: it reads
/// `enable-agent-teammates-v2` and is on unless the provider answers `false`.
/// For an agent's own calls it is evaluated for the agent's creator: see
/// [`rollout`].
pub const AGENT_TEAMMATES_FLAG: feature_flags_core::ProductKey =
    feature_flags_core::product_key!("enable-agent-teammates");
||||||| 969dd62ca1
/// The rollout key for agent teammates, evaluated per user and fail-closed
/// wherever an agent teammate surface is served. For an agent's own calls it
/// is evaluated for the agent's creator: see [`rollout`].
pub const AGENT_TEAMMATES_FLAG: &str = "enable-agent-teammates";
=======
/// The rollout key for agent teammates, evaluated per user and fail-closed
/// wherever an agent teammate surface is served. For an agent's own calls it
/// is evaluated for the agent's creator: see [`rollout`].
pub const AGENT_TEAMMATES_FLAG: feature_flags_core::Flag =
    feature_flags_core::flags::ENABLE_AGENT_TEAMMATES;
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b

/// A credential did not match the service's fixed prefix and random-secret shape.
/// The error deliberately never includes the supplied credential.
#[derive(Debug, Clone, Copy, thiserror::Error)]
#[error("invalid agent credential")]
pub struct InvalidAgentCredential;

/// SHA-256 of an agent's user id (lowercase hex), for telemetry and repository
/// directory names, where the email-bearing `macro|<email>` id must not appear.
pub fn telemetry_id(user_id: &str) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(user_id.as_bytes()))
}

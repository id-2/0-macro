//! Library exports for `coding_agent_worker` (`roxd`).
//!
//! Exposes the session-independent executor lease manager and adapters so
//! `fake_executor` and integration test suites test the exact same production
//! implementations that the `roxd` daemon runs.

pub mod executor;

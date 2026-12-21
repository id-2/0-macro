//! Extension authority: the host decision function, consent, grants, revocation, team policy, leases and audit.
//!
//! Every gate that can run package code on behalf of a caller asks [`Broker::decide`] and nothing else. The SDK
//! route, the HTTP route, the `ExtensionToolSet` adapter and the six agent tool gates all call it, so a Skill text,
//! a tool description or a request field never replaces the evaluation.

/// Closed capability vocabulary, scopes, targets and grant validity.
pub mod capability;
/// Consent bound to a plan digest, grants written from a consent, and revocation.
pub mod consent;
/// The host decision function and the proof type it returns.
pub mod decide;
/// Typed identifiers of the authority module.
pub mod ids;
/// Registry rows for host-created resources, keyed by lease id.
pub mod lease;
/// Rows the broker reads and writes, and the audit entry shape.
pub mod model;
/// Broker-enforced `model.complete` mediation (C1..C4): 24h idempotency dedup, run limits and revocation cancel.
pub mod model_call;
/// Capabilities the composition root supplies.
pub mod ports;
/// Unified host tool-call decision function (section 18) and D11 strictly advisory hook.
pub mod tool_call;

#[cfg(test)]
pub(crate) mod testing;

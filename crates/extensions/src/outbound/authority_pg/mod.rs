//! Postgres adapter for the authority ports: grants, consents, team policies, revocations, leases and audit.
//! This module owns every query on those tables. It reads and bumps `extension_installs.authority_epoch` and
//! reads `extension_installs`, `extension_profiles` and `team_user`, which the lifecycle module owns.

mod audit;
mod broker;
mod leases;
mod model_call;
mod store;

pub use broker::profile_access_in;
pub use store::{ConsentCheck, ConsentRefusal, PgAuthority, Redemption};

#[cfg(test)]
mod test;

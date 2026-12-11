#![deny(missing_docs)]
#![doc = include_str!("../README.md")]

pub mod domain;
pub mod outbound;
pub mod rox_account;

pub use domain::{FeatureFlags, FlagSnapshot, FlagValue, ServiceContext, ServiceFeatureFlags};
pub use rox_account::{
    EffectiveSecurityPosture, RollbackDecision, RollbackSubsystem, RolloutPreconditions,
    RolloutStage, RoxAccountFlags, SideEffectOperation, SideEffectOutcome, StageTransitionError,
    validate_stage_transition,
};

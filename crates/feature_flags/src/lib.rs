#![deny(missing_docs)]
#![doc = include_str!("../README.md")]

pub mod domain;
pub mod outbound;
pub mod rox_account;

pub use domain::{
    FeatureFlags, FlagSnapshot, FlagValue, PRODUCT_KEY_SUFFIX, ProductKey, ServiceContext,
    ServiceFeatureFlags, product_enabled_for, product_enabled_or_fallback,
};
pub use rox_account::{
    EffectiveSecurityPosture, RollbackDecision, RollbackSubsystem, RolloutPreconditions,
    RolloutStage, RoxAccountFlags, SideEffectOperation, SideEffectOutcome, StageTransitionError,
    validate_stage_transition,
};

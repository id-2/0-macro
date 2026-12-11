#![deny(missing_docs)]
#![doc = include_str!("../README.md")]

pub mod domain;
pub mod outbound;

pub use domain::{
    FeatureFlags, FlagSnapshot, FlagValue, PRODUCT_KEY_SUFFIX, ProductKey, ServiceContext,
    ServiceFeatureFlags, product_enabled_for, product_enabled_or_fallback,
};

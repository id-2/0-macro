//! Previous release (0.1.0) of `rox.provider-limits` for rollback compatibility.

use super::{PackageError, ProviderLimits, ProviderReading, QuotaHost};

pub const PACKAGE_ID: &str = "rox.provider-limits";
pub const VERSION: &str = "0.1.0";
pub const HANDLERS: &[&str] = super::HANDLERS;

pub fn poll<H: QuotaHost>(host: &mut H) -> Result<Vec<ProviderReading>, PackageError> {
    ProviderLimits::poll(host)
}

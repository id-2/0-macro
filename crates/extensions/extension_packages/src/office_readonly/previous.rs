//! Previous release (0.1.0) of `rox.office-readonly` for rollback compatibility.

use super::{
    OfficeReadonly, OfficeReadonlyHost, PackageError, ReadonlyPreviewPlan, ViewerPlatform,
};

pub const PACKAGE_ID: &str = "rox.office-readonly";
pub const VERSION: &str = "0.1.0";
pub const HANDLERS: &[&str] = super::HANDLERS;

pub fn open_preview<H: OfficeReadonlyHost>(
    host: &mut H,
    document_id: &str,
    platform: ViewerPlatform,
) -> Result<ReadonlyPreviewPlan, PackageError> {
    OfficeReadonly::open_preview(host, document_id, platform, false)
}

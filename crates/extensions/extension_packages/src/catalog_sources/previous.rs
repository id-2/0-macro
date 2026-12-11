//! Previous release (0.1.0) of `rox.ext-catalog-sources` for rollback compatibility.

use super::{CatalogSources, CatalogSourcesHost, CuratorDraft, PackageError};

pub const PACKAGE_ID: &str = "rox.ext-catalog-sources";
pub const VERSION: &str = "0.1.0";
pub const HANDLERS: &[&str] = super::HANDLERS;

pub fn import_index<H: CatalogSourcesHost>(
    host: &mut H,
    source_url: &str,
    allow_loopback_http: bool,
) -> Result<Vec<CuratorDraft>, PackageError> {
    CatalogSources::import_index(host, source_url, allow_loopback_http)
}

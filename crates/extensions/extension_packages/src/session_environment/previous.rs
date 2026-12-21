//! Previous release (0.1.0) of `rox.session-environment` for rollback compatibility.

use super::{EnvironmentSelection, PackageError, SessionEnvironment, SshEnvHost};

pub const PACKAGE_ID: &str = "rox.session-environment";
pub const VERSION: &str = "0.1.0";
pub const ADAPTER_SCHEME: &str = super::ADAPTER_SCHEME;
pub const HANDLERS: &[&str] = super::HANDLERS;

pub fn set_selection<H: SshEnvHost>(
    host: &mut H,
    session_id: &str,
    host_alias: &str,
    remote_cwd: &str,
) -> Result<EnvironmentSelection, PackageError> {
    SessionEnvironment::set_selection(host, session_id, host_alias, remote_cwd)
}

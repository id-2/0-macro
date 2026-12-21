//! Previous release (0.1.0) of `rox.read-aloud` for rollback compatibility.

use super::{PackageError, ReadAloud, ReadAloudHost, SpeechPlan};

pub const PACKAGE_ID: &str = "rox.read-aloud";
pub const VERSION: &str = "0.1.0";
pub const HANDLERS: &[&str] = super::HANDLERS;

pub fn plan_for_message<H: ReadAloudHost>(
    host: &H,
    message_id: &str,
) -> Result<SpeechPlan, PackageError> {
    ReadAloud::plan_for_message(host, message_id)
}

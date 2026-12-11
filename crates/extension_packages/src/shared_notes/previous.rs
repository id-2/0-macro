//! Previous release 0.1.0 server entry for `rox.shared-notes` (rollback target).

pub const PACKAGE_ID: &str = "rox.shared-notes";
pub const VERSION: &str = "0.1.0";

pub struct SharedNotesV010;

impl SharedNotesV010 {
    pub const HANDLERS: &'static [&'static str] =
        &["toolNotesRead", "toolNotesPropose", "toolNotesResolve"];
}

//! Previous release 0.1.0 clean-room server entry for `rox.specialists`.

pub const PACKAGE_ID: &str = "rox.specialists";
pub const VERSION: &str = "0.1.0";

pub struct SpecialistsV010;

impl SpecialistsV010 {
    pub const HANDLERS: &'static [&'static str] = &[
        "toolReadState",
        "toolUpdateState",
        "onSessionOpened",
        "runAutoComplete",
    ];
}

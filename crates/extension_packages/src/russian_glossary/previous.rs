//! Previous release 0.1.0 server entry for `rox.russian-glossary`.

pub const PACKAGE_ID: &str = "rox.russian-glossary";
pub const VERSION: &str = "0.1.0";

pub struct RussianGlossaryV010;

impl RussianGlossaryV010 {
    pub const HANDLERS: &'static [&'static str] = &["toolGlossaryLookup"];
}

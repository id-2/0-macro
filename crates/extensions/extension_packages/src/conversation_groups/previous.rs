//! Previous release 0.1.0 server entry for `rox.conversation-groups`.

pub const PACKAGE_ID: &str = "rox.conversation-groups";
pub const VERSION: &str = "0.1.0";

pub struct ConversationGroupsV010;

impl ConversationGroupsV010 {
    pub const HANDLERS: &'static [&'static str] = &["onSessionClosed"];
}

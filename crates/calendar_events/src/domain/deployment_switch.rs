//! The calendar product capabilities a deployment can switch off.
//!
//! Each switch is one environment variable, read by more than one service
//! (calendar service, document storage, every AI/MCP host). This module is
//! the one definition of its name, its fallback and how its value parses, so
//! every host resolves it the same way: unset is on, `false` is off. An
//! operator stops a capability everywhere by setting the variable to `false`.

#[cfg(test)]
mod test;

/// A product capability that is on unless the deployment sets its variable
/// to `false`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeploymentSwitch {
    env: &'static str,
}

/// Read-only calendar projections shared with current teammates, and the AI
/// tools that read them.
pub const TEAM_CALENDAR_SHARING: DeploymentSwitch = DeploymentSwitch {
    env: "CALENDAR_TEAM_SHARING_ENABLED",
};

/// The agent's `AddSharedCalendarEvent` copy of a channel-shared event.
pub const ADD_SHARED_EVENT: DeploymentSwitch = DeploymentSwitch {
    env: "ENABLE_CALENDAR_ADD_SHARED_EVENT",
};

impl DeploymentSwitch {
    /// The environment variable (and Doppler key) that switches it.
    pub const fn env(self) -> &'static str {
        self.env
    }

    /// Resolve the variable's raw value: unset is on, `true` is on, `false`
    /// is off. Any other value is off and logged, so a mistyped value never
    /// turns a capability on that an operator meant to stop.
    pub fn resolve(self, raw: Option<&str>) -> bool {
        let Some(raw) = raw else {
            return true;
        };
        match raw.trim().parse::<bool>() {
            Ok(enabled) => enabled,
            Err(_) => {
                tracing::warn!(
                    switch = self.env,
                    "unreadable deployment switch value; the capability stays off"
                );
                false
            }
        }
    }
}

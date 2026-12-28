//! Domain models and validation for daily brief settings.

#[cfg(test)]
mod test;

use std::collections::HashSet;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// Minutes in a day: `show_at` stays below it.
pub const MINUTES_IN_DAY: i16 = 24 * 60;
/// The time the brief opens for a person who has not chosen one: 09:00.
pub const DEFAULT_SHOW_AT: i16 = 9 * 60;
/// The most sources a person can leave out.
pub const MAX_HIDDEN_SOURCES: usize = 64;
/// The longest source id, in bytes.
pub const MAX_SOURCE_ID_BYTES: usize = 64;

/// What a person chose for their daily brief.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DailyBriefSettings {
    /// Whether the brief opens by itself once a day.
    pub enabled: bool,
    /// The earliest time it opens, in minutes after midnight where the person
    /// is.
    pub show_at: i16,
    /// The web app's ids of the sources the brief leaves out.
    pub hidden_sources: Vec<String>,
}

impl Default for DailyBriefSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            show_at: DEFAULT_SHOW_AT,
            hidden_sources: Vec::new(),
        }
    }
}

/// A person's settings and the last day the brief opened by itself.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DailyBriefState {
    /// What the person chose, or the defaults.
    pub settings: DailyBriefSettings,
    /// The last day it opened, in the person's time zone then.
    pub last_shown_on: Option<NaiveDate>,
}

/// Errors returned by the daily briefs service.
#[derive(Debug, thiserror::Error)]
pub enum DailyBriefError {
    /// The request is not one the app could have made.
    #[error("invalid daily brief request: {0}")]
    Invalid(&'static str),
    /// Any other internal error.
    #[error("internal daily brief error: {0:?}")]
    Internal(rootcause::Report),
}

fn is_source_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_SOURCE_ID_BYTES
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

impl DailyBriefSettings {
    /// Checks that the time is within a day and the sources are bounded and
    /// named once.
    pub fn validate(&self) -> Result<(), DailyBriefError> {
        if !(0..MINUTES_IN_DAY).contains(&self.show_at) {
            return Err(DailyBriefError::Invalid("the time is not within a day"));
        }

        if self.hidden_sources.len() > MAX_HIDDEN_SOURCES {
            return Err(DailyBriefError::Invalid("too many sources"));
        }

        if !self.hidden_sources.iter().all(|id| is_source_id(id)) {
            return Err(DailyBriefError::Invalid("a source's id is not valid"));
        }

        let mut seen = HashSet::new();
        if !self.hidden_sources.iter().all(|id| seen.insert(id)) {
            return Err(DailyBriefError::Invalid("a source is listed twice"));
        }

        Ok(())
    }
}

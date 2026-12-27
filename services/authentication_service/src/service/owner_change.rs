use serde::Serialize;
use serde_json::Value;
use uuid::Uuid;

/// The exact impact approved by the owner's signed preview.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Change {
    pub target: Uuid,
    pub before: Value,
    pub after: Value,
}

#[derive(Debug)]
pub(crate) enum ChangeError {
    Invalid,
    Conflict,
    Forbidden,
    /// The change would leave the console without an owner who can sign in.
    LastOwner,
    /// Other work holds the account; the same command can be sent again.
    Busy,
    Missing,
    Database(sqlx::Error),
}

impl From<sqlx::Error> for ChangeError {
    fn from(error: sqlx::Error) -> Self {
        match error.as_database_error() {
            Some(e) if e.is_unique_violation() || e.is_foreign_key_violation() => Self::Conflict,
            Some(e) if e.is_check_violation() => Self::Invalid,
            _ => Self::Database(error),
        }
    }
}

#[cfg(test)]
mod test;

use std::{collections::HashSet, fmt};

use macro_user_id::{email::Email, handle::ROX_MAIL_DOMAIN};
use serde_json::Value;

/// The configured signup admission policy.
#[derive(Clone, Eq, PartialEq)]
pub enum SignupPolicy {
    /// Admit every external signup origin (still rejecting issued `@rox.one` addresses).
    AllowAll,
    /// Admit public signups only when their normalized email is explicitly listed.
    EmailAllowlist { allowed_emails: HashSet<String> },
}

impl SignupPolicy {
    /// Create a policy that admits every external signup origin.
    pub fn allow_all() -> Self {
        Self::AllowAll
    }

    /// Create an exact-address allowlist from a JSON array of email strings.
    ///
    /// Does not grant implicit domain trust to `@rox.one` or `+` aliases.
    pub fn from_allowlist_json(raw_json: &str) -> Result<Self, SignupPolicyConfigError> {
        let value = serde_json::from_str::<Value>(raw_json)
            .map_err(|_| SignupPolicyConfigError::MalformedJson)?;
        let Value::Array(entries) = value else {
            return Err(SignupPolicyConfigError::ExpectedArray);
        };

        let allowed_emails = entries
            .iter()
            .enumerate()
            .map(|(index, entry)| normalize_allowlist_entry(index, entry))
            .collect::<Result<HashSet<_>, _>>()?;

        if allowed_emails.is_empty() {
            return Err(SignupPolicyConfigError::EmptyAllowlist);
        }

        Ok(Self::EmailAllowlist { allowed_emails })
    }

    /// Authorize a public signup email address.
    ///
    /// Issued `@rox.one` mailbox addresses (and their `+` aliases) never bypass
    /// closed signup policies and cannot register a second account unless the
    /// exact address is explicitly present in an allowlist.
    pub fn authorize_public_email(&self, email: &str) -> Result<(), SignupPolicyDenial> {
        let normalized_email = normalize_public_email(email)?;
        match self {
            Self::AllowAll => {
                if is_issued_rox_mailbox_domain(&normalized_email) {
                    Err(SignupPolicyDenial::IssuedDomainNotAllowed)
                } else {
                    Ok(())
                }
            }
            Self::EmailAllowlist { allowed_emails } => {
                if allowed_emails.contains(&normalized_email) {
                    Ok(())
                } else {
                    Err(SignupPolicyDenial::PublicEmailNotAllowed)
                }
            }
        }
    }

    /// Return the number of configured addresses for allowlist policies.
    pub fn allowed_email_count(&self) -> Option<usize> {
        match self {
            Self::AllowAll => None,
            Self::EmailAllowlist { allowed_emails } => Some(allowed_emails.len()),
        }
    }
}

impl fmt::Debug for SignupPolicy {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AllowAll => formatter.write_str("SignupPolicy::AllowAll"),
            Self::EmailAllowlist { allowed_emails } => formatter
                .debug_struct("SignupPolicy::EmailAllowlist")
                .field("allowed_email_count", &allowed_emails.len())
                .finish(),
        }
    }
}

/// A redacted policy configuration error.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum SignupPolicyConfigError {
    /// The setting was not valid JSON.
    #[error("signup allowlist must be valid JSON")]
    MalformedJson,
    /// The setting was valid JSON, but not an array.
    #[error("signup allowlist must be a JSON array")]
    ExpectedArray,
    /// An array entry was not a string.
    #[error("signup allowlist entry at index {index} must be a string")]
    NonStringEntry {
        /// The zero-based array index of the invalid entry.
        index: usize,
    },
    /// An array entry was blank after trimming whitespace.
    #[error("signup allowlist entry at index {index} must not be blank")]
    BlankEntry {
        /// The zero-based array index of the blank entry.
        index: usize,
    },
    /// An array entry was not a valid email address.
    #[error("signup allowlist entry at index {index} must be a valid email address")]
    InvalidEmail {
        /// The zero-based array index of the invalid entry.
        index: usize,
    },
    /// The allowlist did not contain any usable email addresses.
    #[error("signup allowlist must contain at least one email address")]
    EmptyAllowlist,
}

/// A redacted policy denial.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum SignupPolicyDenial {
    /// The public signup email was not admitted by the configured policy.
    #[error("signup is not allowed for this email address")]
    PublicEmailNotAllowed,
    /// Issued `@rox.one` mailbox addresses cannot be used to register a new account.
    #[error("issued rox mailbox addresses cannot be used for new account signup")]
    IssuedDomainNotAllowed,
    /// The public signup email could not be parsed.
    #[error("signup email address is invalid")]
    InvalidPublicEmail,
}

fn normalize_allowlist_entry(
    index: usize,
    entry: &Value,
) -> Result<String, SignupPolicyConfigError> {
    let Some(email) = entry.as_str() else {
        return Err(SignupPolicyConfigError::NonStringEntry { index });
    };

    normalize_config_email(index, email)
}

fn normalize_config_email(index: usize, email: &str) -> Result<String, SignupPolicyConfigError> {
    let trimmed_email = email.trim();
    if trimmed_email.is_empty() {
        return Err(SignupPolicyConfigError::BlankEntry { index });
    }

    normalize_email(trimmed_email).map_err(|_| SignupPolicyConfigError::InvalidEmail { index })
}

fn normalize_public_email(email: &str) -> Result<String, SignupPolicyDenial> {
    let trimmed_email = email.trim();
    if trimmed_email.is_empty() {
        return Err(SignupPolicyDenial::InvalidPublicEmail);
    }

    normalize_email(trimmed_email).map_err(|_| SignupPolicyDenial::InvalidPublicEmail)
}

fn normalize_email(email: &str) -> Result<String, ()> {
    Email::parse_from_str(email).map_err(|_| ())?;
    let lowercased_email = email.to_lowercase();
    Email::parse_from_str(&lowercased_email).map_err(|_| ())?;
    Ok(lowercased_email)
}

fn is_issued_rox_mailbox_domain(normalized_email: &str) -> bool {
    normalized_email
        .rsplit_once('@')
        .is_some_and(|(_, domain)| domain.eq_ignore_ascii_case(ROX_MAIL_DOMAIN))
}

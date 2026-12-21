//! Managed staff-role registry.
//!
//! Staff privileges are never inferred from an email domain such as `@rox.one`
//! or from `+` address aliases. A principal is treated as staff only when its
//! exact normalized user id (or immutable account id) holds an active grant in
//! the managed registry.

use std::collections::{HashMap, HashSet};
use std::sync::{OnceLock, RwLock};

/// Explicit staff roles stored in the managed `staff_roles` registry.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum StaffRole {
    /// Full platform operator.
    Admin,
    /// Customer support operator.
    Support,
    /// Operations / incident responder.
    Operator,
    /// Custom named role from the managed registry.
    Custom(String),
}

impl StaffRole {
    /// Parse a role name from database or environment configuration.
    pub fn parse(value: &str) -> Option<Self> {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return None;
        }
        Some(match trimmed.to_ascii_lowercase().as_str() {
            "admin" => Self::Admin,
            "support" => Self::Support,
            "operator" => Self::Operator,
            other => Self::Custom(other.to_owned()),
        })
    }

    /// Canonical lowercase role name.
    pub fn as_str(&self) -> &str {
        match self {
            Self::Admin => "admin",
            Self::Support => "support",
            Self::Operator => "operator",
            Self::Custom(name) => name.as_str(),
        }
    }
}

/// In-memory view of the managed staff registry.
///
/// Exact matching only:
/// - No wildcard domain matching (`*@rox.one` is never trusted).
/// - No `+` alias collapsing (`staff+tag@rox.one` does not inherit `staff@rox.one`).
#[derive(Clone, Debug, Default)]
pub struct StaffRegistry {
    /// Active staff user ids (`macro|<exact-lowercase-email>`) with reference counts.
    user_ids: HashMap<String, usize>,
    /// Active immutable account ids (`UUID` lowercase strings) with reference counts.
    account_ids: HashMap<String, usize>,
}

impl StaffRegistry {
    /// Creates an empty fail-closed staff registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds a registry from exact user ids or email addresses.
    pub fn from_user_ids<I, S>(entries: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut registry = Self::new();
        for entry in entries {
            registry.grant_user_id(entry.as_ref());
        }
        registry
    }

    /// Grants staff status to an exact user id (`macro|email`) or exact email.
    /// Rejects blank strings and domain wildcards.
    pub fn grant_user_id(&mut self, user_id_or_email: &str) -> bool {
        let Some(normalized) = normalize_staff_principal(user_id_or_email) else {
            return false;
        };
        *self.user_ids.entry(normalized).or_insert(0) += 1;
        true
    }

    /// Revokes one grant for an exact user id or email.
    pub fn revoke_user_id(&mut self, user_id_or_email: &str) {
        let Some(normalized) = normalize_staff_principal(user_id_or_email) else {
            return;
        };
        if let Some(count) = self.user_ids.get_mut(&normalized) {
            if *count <= 1 {
                self.user_ids.remove(&normalized);
            } else {
                *count -= 1;
            }
        }
    }

    /// Replaces the entire user id set with a fresh snapshot from the managed database table.
    pub fn replace_user_ids<I, S>(&mut self, entries: I)
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut next: HashMap<String, usize> = HashMap::new();
        for entry in entries {
            if let Some(normalized) = normalize_staff_principal(entry.as_ref()) {
                next.insert(normalized, 1);
            }
        }
        self.user_ids = next;
    }

    /// Grants staff status to an immutable `account_id` UUID string.
    pub fn grant_account_id(&mut self, account_id: &str) -> bool {
        let trimmed = account_id.trim().to_ascii_lowercase();
        if trimmed.is_empty() {
            return false;
        }
        *self.account_ids.entry(trimmed).or_insert(0) += 1;
        true
    }

    /// Revokes one grant for an immutable `account_id` UUID string.
    pub fn revoke_account_id(&mut self, account_id: &str) {
        let trimmed = account_id.trim().to_ascii_lowercase();
        if let Some(count) = self.account_ids.get_mut(&trimmed) {
            if *count <= 1 {
                self.account_ids.remove(&trimmed);
            } else {
                *count -= 1;
            }
        }
    }

    /// Returns `true` only if the exact normalized user id is actively granted staff status.
    ///
    /// Never matches by domain and never collapses `+` aliases.
    pub fn is_staff_user(&self, user_id: &str) -> bool {
        let Some(normalized) = normalize_staff_principal(user_id) else {
            return false;
        };
        self.user_ids.contains_key(&normalized)
    }

    /// Returns `true` only if the immutable `account_id` holds an active staff grant.
    pub fn is_staff_account(&self, account_id: &str) -> bool {
        let trimmed = account_id.trim().to_ascii_lowercase();
        !trimmed.is_empty() && self.account_ids.contains_key(&trimmed)
    }

    /// Returns the active staff user ids (for diagnostics/auditing without secrets).
    pub fn active_user_ids(&self) -> HashSet<String> {
        self.user_ids.keys().cloned().collect()
    }
}

/// Normalizes an exact `macro|<email>` or `<email>` entry into `macro|<lowercased_email>`.
///
/// Rejects wildcards (`*`, `@domain`), empty strings, and strings without `@`.
pub fn normalize_staff_principal(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.contains('*') {
        return None;
    }
    let email = trimmed
        .strip_prefix("macro|")
        .or_else(|| trimmed.strip_prefix("MACRO|"))
        .unwrap_or(trimmed);
    let (local, domain) = email.split_once('@')?;
    if local.is_empty() || domain.is_empty() || domain.contains('@') {
        return None;
    }
    Some(format!("macro|{}", email.to_ascii_lowercase()))
}

static GLOBAL_STAFF_REGISTRY: OnceLock<RwLock<StaffRegistry>> = OnceLock::new();

fn init_from_env() -> StaffRegistry {
    let mut registry = StaffRegistry::new();
    let Ok(raw) = std::env::var("ROX_STAFF_USER_IDS") else {
        return registry;
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return registry;
    }
    let body = trimmed
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(trimmed);
    for entry in body.split(',') {
        let cleaned = entry.trim().trim_matches('"').trim_matches('\'');
        registry.grant_user_id(cleaned);
    }
    registry
}

/// Returns the process-wide managed staff registry.
pub fn global_staff_registry() -> &'static RwLock<StaffRegistry> {
    GLOBAL_STAFF_REGISTRY.get_or_init(|| RwLock::new(init_from_env()))
}

/// Checks whether an exact user id is registered as staff in the process-wide managed registry.
pub fn is_registered_staff(user_id: &str) -> bool {
    global_staff_registry()
        .read()
        .map(|guard| guard.is_staff_user(user_id))
        .unwrap_or(false)
}

/// Checks whether an immutable `account_id` is registered as staff in the process-wide registry.
pub fn is_registered_staff_account(account_id: &str) -> bool {
    global_staff_registry()
        .read()
        .map(|guard| guard.is_staff_account(account_id))
        .unwrap_or(false)
}

/// Synchronizes the process-wide staff registry with an authoritative list of active staff user ids
/// loaded from `staff_roles` + `account_user_links`.
pub fn sync_staff_user_ids<I, S>(entries: I)
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    if let Ok(mut guard) = global_staff_registry().write() {
        guard.replace_user_ids(entries);
    }
}

/// RAII guard that grants staff status to an exact principal for the duration of a test or scope.
pub struct ScopedStaffGrant {
    principal: String,
}

impl ScopedStaffGrant {
    /// Grants staff status to `user_id_or_email` until this guard is dropped.
    pub fn grant(user_id_or_email: &str) -> Self {
        if let Ok(mut guard) = global_staff_registry().write() {
            guard.grant_user_id(user_id_or_email);
        }
        Self {
            principal: user_id_or_email.to_owned(),
        }
    }
}

impl Drop for ScopedStaffGrant {
    fn drop(&mut self) {
        if let Ok(mut guard) = global_staff_registry().write() {
            guard.revoke_user_id(&self.principal);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rox_domain_alone_never_grants_staff() {
        let registry = StaffRegistry::new();
        assert!(!registry.is_staff_user("macro|anyone@rox.one"));
        assert!(!registry.is_staff_user("macro|admin@rox.one"));
    }

    #[test]
    fn exact_match_excludes_plus_aliases_and_wildcards() {
        let mut registry = StaffRegistry::new();
        assert!(!registry.grant_user_id("*@rox.one"));
        assert!(!registry.grant_user_id("@rox.one"));
        assert!(registry.grant_user_id("macro|operator@rox.one"));

        assert!(registry.is_staff_user("macro|operator@rox.one"));
        assert!(registry.is_staff_user("macro|OPERATOR@ROX.ONE"));
        assert!(!registry.is_staff_user("macro|operator+test@rox.one"));
        assert!(!registry.is_staff_user("macro|other@rox.one"));

        registry.revoke_user_id("macro|operator@rox.one");
        assert!(!registry.is_staff_user("macro|operator@rox.one"));
    }

    #[test]
    fn scoped_grant_is_refcounted_and_cleaned_on_drop() {
        let principal = "macro|scoped-staff-unit@rox.one";
        assert!(!is_registered_staff(principal));
        {
            let _g1 = ScopedStaffGrant::grant(principal);
            assert!(is_registered_staff(principal));
            assert!(!is_registered_staff("macro|scoped-staff-unit+plus@rox.one"));
            {
                let _g2 = ScopedStaffGrant::grant(principal);
                assert!(is_registered_staff(principal));
            }
            assert!(is_registered_staff(principal));
        }
        assert!(!is_registered_staff(principal));
    }
}

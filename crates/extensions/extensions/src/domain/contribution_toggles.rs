//! Per-contribution disable persistence (U26).
//!
//! Disable rows are keyed by `(install_id, contribution_id)` so toggling a
//! single contribution off survives package updates (updates preserve
//! `install_id`).

use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::models::InstallId;

/// One persisted row of `extension_contribution_disables`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContributionDisableRecord {
    /// Install id (preserved across package updates).
    pub install_id: InstallId,
    /// Contribution id inside the package.
    pub contribution_id: String,
    /// True when the contribution is individually disabled.
    pub disabled: bool,
    /// User id that changed the toggle.
    pub updated_by: String,
    /// Last update timestamp.
    pub updated_at: DateTime<Utc>,
}

/// Build the fast lookup set of disabled `(install_id, contribution_id)` pairs.
#[must_use]
pub fn disabled_set(records: &[ContributionDisableRecord]) -> BTreeSet<(InstallId, String)> {
    records
        .iter()
        .filter(|record| record.disabled)
        .map(|record| (record.install_id, record.contribution_id.clone()))
        .collect()
}

/// Check whether one contribution of `install_id` is disabled.
#[must_use]
pub fn is_contribution_disabled(
    disabled: &BTreeSet<(InstallId, String)>,
    install_id: InstallId,
    contribution_id: &str,
) -> bool {
    disabled.contains(&(install_id, contribution_id.to_owned()))
}

/// Filter out items whose contribution id is disabled for `install_id`.
#[must_use]
pub fn filter_enabled_contributions<T>(
    install_id: InstallId,
    items: Vec<T>,
    disabled: &BTreeSet<(InstallId, String)>,
    id_of: impl Fn(&T) -> &str,
) -> Vec<T> {
    items
        .into_iter()
        .filter(|item| !is_contribution_disabled(disabled, install_id, id_of(item)))
        .collect()
}

/// Return the disabled contribution ids belonging to `install_id`, sorted.
#[must_use]
pub fn disabled_ids_for_install(
    disabled: &BTreeSet<(InstallId, String)>,
    install_id: InstallId,
) -> Vec<String> {
    disabled
        .iter()
        .filter(|(id, _)| *id == install_id)
        .map(|(_, contribution_id)| contribution_id.clone())
        .collect()
}

#[cfg(test)]
mod test {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn filters_only_disabled_contributions_for_matching_install() {
        let i1 = InstallId(Uuid::from_u128(1));
        let i2 = InstallId(Uuid::from_u128(2));
        let records = vec![
            ContributionDisableRecord {
                install_id: i1,
                contribution_id: "panel-a".to_owned(),
                disabled: true,
                updated_by: "macro|alice@example.test".to_owned(),
                updated_at: DateTime::UNIX_EPOCH,
            },
            ContributionDisableRecord {
                install_id: i1,
                contribution_id: "panel-b".to_owned(),
                disabled: false,
                updated_by: "macro|alice@example.test".to_owned(),
                updated_at: DateTime::UNIX_EPOCH,
            },
            ContributionDisableRecord {
                install_id: i2,
                contribution_id: "panel-c".to_owned(),
                disabled: true,
                updated_by: "macro|alice@example.test".to_owned(),
                updated_at: DateTime::UNIX_EPOCH,
            },
        ];

        let set = disabled_set(&records);
        let kept = filter_enabled_contributions(
            i1,
            vec!["panel-a", "panel-b", "panel-c"],
            &set,
            |id| id,
        );
        assert_eq!(kept, vec!["panel-b", "panel-c"]);
        assert_eq!(disabled_ids_for_install(&set, i1), vec!["panel-a".to_owned()]);
    }
}
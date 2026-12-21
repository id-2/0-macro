//! Platform admin access management (`owner_platform_admins`):
//! allows admitted owners to view, grant (by email), and revoke access to `/app/owner`
//! while enforcing last-owner protection so platform access can never be locked out.

use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{PgConnection, Row};
use uuid::Uuid;

use super::owner_change::{Change, ChangeError};
use super::owner_supply::deterministic_target_uuid;

pub const DEFAULT_BOOTSTRAP_OWNER_EMAIL: &str = "hi@rox.one";
const ALLOWED_ROLES: &[&str] = &["owner", "admin"];

pub fn normalize_admin_email(raw: &str) -> Option<String> {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.len() < 5 || trimmed.len() > 254 {
        return None;
    }
    let (local, domain) = trimmed.split_once('@')?;
    if local.is_empty()
        || domain.is_empty()
        || !domain.contains('.')
        || trimmed.contains(char::is_whitespace)
    {
        return None;
    }
    Some(trimmed)
}

pub(crate) async fn read(conn: &mut PgConnection, _query: Value) -> Result<Value, ChangeError> {
    let rows = sqlx::query(
        "SELECT admin_id, email, account_id, role, note, granted_at, revoked_at
         FROM owner_platform_admins
         ORDER BY CASE WHEN revoked_at IS NULL THEN 0 ELSE 1 END,
                  CASE WHEN role = 'owner' THEN 0 ELSE 1 END,
                  granted_at ASC",
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(ChangeError::Database)?;

    let mut items = Vec::with_capacity(rows.len());
    let mut active_owners = 0_usize;
    for row in rows {
        let role: String = row.try_get("role").map_err(ChangeError::Database)?;
        let revoked_at: Option<DateTime<Utc>> =
            row.try_get("revoked_at").map_err(ChangeError::Database)?;
        if revoked_at.is_none() && role == "owner" {
            active_owners += 1;
        }
        items.push(json!({
            "admin_id": row.try_get::<Uuid, _>("admin_id").map_err(ChangeError::Database)?,
            "email": row.try_get::<String, _>("email").map_err(ChangeError::Database)?,
            "account_id": row.try_get::<Option<Uuid>, _>("account_id").map_err(ChangeError::Database)?,
            "role": role,
            "note": row.try_get::<String, _>("note").map_err(ChangeError::Database)?,
            "granted_at": row.try_get::<DateTime<Utc>, _>("granted_at").map_err(ChangeError::Database)?,
            "revoked_at": revoked_at,
            "active": revoked_at.is_none(),
        }));
    }

    Ok(json!({
        "admins": items,
        "active_owner_count": active_owners,
        "bootstrap_email": DEFAULT_BOOTSTRAP_OWNER_EMAIL,
        "generated_at": Utc::now(),
    }))
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum AdminCommand {
    GrantAdmin {
        email: String,
        #[serde(default = "default_admin_role")]
        role: String,
        #[serde(default)]
        note: String,
    },
    RevokeAdmin {
        email: String,
    },
}

fn default_admin_role() -> String {
    "admin".to_owned()
}

pub(crate) enum Prepared {
    GrantAdmin {
        email: String,
        role: String,
        note: String,
    },
    RevokeAdmin {
        email: String,
    },
}

pub(crate) async fn prepare(
    conn: &mut PgConnection,
    input: &Value,
) -> Result<(Change, Prepared), ChangeError> {
    let cmd = AdminCommand::deserialize(input).map_err(|_| ChangeError::Invalid)?;
    match cmd {
        AdminCommand::GrantAdmin { email, role, note } => {
            let email = normalize_admin_email(&email).ok_or(ChangeError::Invalid)?;
            if !ALLOWED_ROLES.contains(&role.as_str()) {
                return Err(ChangeError::Invalid);
            }
            let note: String = note.trim().chars().take(200).collect();
            let existing = sqlx::query(
                "SELECT admin_id, role, note, revoked_at
                 FROM owner_platform_admins
                 WHERE lower(email) = $1 FOR UPDATE",
            )
            .bind(&email)
            .fetch_optional(&mut *conn)
            .await
            .map_err(ChangeError::Database)?;

            let target = deterministic_target_uuid("owner_admin", &email);
            let before = match existing {
                Some(row) => json!({
                    "email": email,
                    "role": row.try_get::<String, _>("role").map_err(ChangeError::Database)?,
                    "note": row.try_get::<String, _>("note").map_err(ChangeError::Database)?,
                    "active": row.try_get::<Option<DateTime<Utc>>, _>("revoked_at").map_err(ChangeError::Database)?.is_none(),
                }),
                None => json!(null),
            };
            let after = json!({
                "email": email,
                "role": role,
                "note": note,
                "active": true,
            });
            Ok((
                Change {
                    target,
                    before,
                    after,
                },
                Prepared::GrantAdmin { email, role, note },
            ))
        }
        AdminCommand::RevokeAdmin { email } => {
            let email = normalize_admin_email(&email).ok_or(ChangeError::Invalid)?;
            let row = sqlx::query(
                "SELECT admin_id, role, revoked_at
                 FROM owner_platform_admins
                 WHERE lower(email) = $1 FOR UPDATE",
            )
            .bind(&email)
            .fetch_optional(&mut *conn)
            .await
            .map_err(ChangeError::Database)?
            .ok_or(ChangeError::Missing)?;

            let role: String = row.try_get("role").map_err(ChangeError::Database)?;
            let revoked_at: Option<DateTime<Utc>> =
                row.try_get("revoked_at").map_err(ChangeError::Database)?;
            if revoked_at.is_some() {
                return Err(ChangeError::Conflict);
            }
            if role == "owner" {
                let active_owners: i64 = sqlx::query(
                    "SELECT COUNT(*)::bigint AS n
                     FROM owner_platform_admins
                     WHERE role = 'owner' AND revoked_at IS NULL",
                )
                .fetch_one(&mut *conn)
                .await
                .map_err(ChangeError::Database)?
                .try_get("n")
                .map_err(ChangeError::Database)?;
                if active_owners <= 1 {
                    return Err(ChangeError::Forbidden);
                }
            }
            let target = deterministic_target_uuid("owner_admin", &email);
            Ok((
                Change {
                    target,
                    before: json!({"email": email, "role": role, "active": true}),
                    after: json!({"email": email, "role": role, "active": false}),
                },
                Prepared::RevokeAdmin { email },
            ))
        }
    }
}

impl Prepared {
    pub(crate) async fn apply(
        self,
        conn: &mut PgConnection,
        owner: Uuid,
        command_id: Uuid,
    ) -> Result<Value, ChangeError> {
        match self {
            Prepared::GrantAdmin { email, role, note } => {
                // Best-effort link to existing account if this email already registered
                let matched_account: Option<Uuid> = sqlx::query(
                    r#"SELECT l.account_id
                       FROM account_user_links l
                       JOIN rox_user u ON u.id = l.rox_user_id
                       LEFT JOIN handles h ON h.account_id = l.account_id AND h.state = 'active'
                       WHERE lower(COALESCE(u.email, '')) = $1
                          OR lower(COALESCE(h.normalized, '') || '@rox.one') = $1
                       LIMIT 1"#,
                )
                .bind(&email)
                .fetch_optional(&mut *conn)
                .await
                .map_err(ChangeError::Database)?
                .and_then(|r| r.try_get("account_id").ok());

                sqlx::query(
                    "INSERT INTO owner_platform_admins (
                        email, account_id, role, note, granted_by_account_id, granted_by_command_id, granted_at, revoked_at
                    ) VALUES ($1,$2,$3,$4,$5,$6,now(),NULL)
                    ON CONFLICT ((lower(email))) DO UPDATE SET
                        account_id = COALESCE(EXCLUDED.account_id, owner_platform_admins.account_id),
                        role = EXCLUDED.role,
                        note = EXCLUDED.note,
                        granted_by_account_id = EXCLUDED.granted_by_account_id,
                        granted_by_command_id = EXCLUDED.granted_by_command_id,
                        granted_at = now(),
                        revoked_at = NULL,
                        revoked_by_command_id = NULL",
                )
                .bind(&email)
                .bind(matched_account)
                .bind(&role)
                .bind(&note)
                .bind(owner)
                .bind(command_id)
                .execute(&mut *conn)
                .await
                .map_err(ChangeError::Database)?;

                Ok(json!({
                    "email": email,
                    "role": role,
                    "account_id": matched_account,
                    "active": true,
                    "owner_account_id": owner,
                    "command_id": command_id,
                }))
            }
            Prepared::RevokeAdmin { email } => {
                sqlx::query(
                    "UPDATE owner_platform_admins
                     SET revoked_at = now(), revoked_by_command_id = $2
                     WHERE lower(email) = $1",
                )
                .bind(&email)
                .bind(command_id)
                .execute(&mut *conn)
                .await
                .map_err(ChangeError::Database)?;

                Ok(json!({
                    "email": email,
                    "active": false,
                    "owner_account_id": owner,
                    "command_id": command_id,
                }))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_validates_admin_emails() {
        assert_eq!(
            normalize_admin_email("  Hi@Rox.One "),
            Some("hi@rox.one".to_owned())
        );
        assert_eq!(normalize_admin_email("not-an-email"), None);
        assert_eq!(normalize_admin_email("a@b"), None);
        assert_eq!(normalize_admin_email("a b@rox.one"), None);
    }
}

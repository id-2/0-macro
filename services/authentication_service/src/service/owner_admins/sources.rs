//! Every source that opens the owner console, and who can use one right now.
//!
//! The console and the last-administrator rules read the same sources here, so
//! a source can't open the console without also counting as a way in.

#[cfg(test)]
mod test;

use sqlx::{PgConnection, Row};
use uuid::Uuid;

use super::{DEFAULT_BOOTSTRAP_OWNER_EMAIL, normalize_admin_email};

/// Held by whatever reads or changes who can administer the platform. It is
/// taken before any account row, or two transactions could deadlock.
pub(crate) const ADMIN_LOCK: i64 = i64::from_be_bytes(*b"roxowner");

/// Where owner console access comes from in this deployment.
#[derive(Clone, Debug, Default)]
pub struct AdminSources {
    /// `ROX_OWNER_ACCOUNT_ID`.
    pub(crate) account: Option<Uuid>,
    /// `ROX_OWNER_EMAILS`: sign-in addresses, or addresses of claimed handles.
    pub(crate) emails: Vec<String>,
    /// Whether live rows of `owner_platform_admins` count.
    pub(crate) grants: bool,
}

impl AdminSources {
    /// The sources this deployment configures.
    pub(crate) fn from_env() -> Self {
        let setting = |key| rox_env_var::optional_read_env_var(key).ok().flatten();
        Self {
            account: parse_account(setting("ROX_OWNER_ACCOUNT_ID").as_deref()),
            emails: match setting("ROX_OWNER_EMAILS") {
                Some(emails) => parse_emails(&emails),
                None => vec![DEFAULT_BOOTSTRAP_OWNER_EMAIL.to_owned()],
            },
            grants: true,
        }
    }

    /// Whether nothing is configured, so nobody can be admitted.
    pub(crate) fn is_empty(&self) -> bool {
        self.account.is_none() && self.emails.is_empty() && !self.grants
    }

    /// Whether any source admits `account`. The caller has checked that the
    /// account can sign in.
    pub(crate) async fn admits(
        &self,
        conn: &mut PgConnection,
        account: Uuid,
    ) -> Result<bool, sqlx::Error> {
        if Some(account) == self.account {
            return Ok(true);
        }
        if self.emails.is_empty() && !self.grants {
            return Ok(false);
        }
        let rows = sqlx::query(
            r#"SELECT lower(COALESCE(u.email, '')) AS email,
                      lower(COALESCE(h.normalized, '')) AS handle
               FROM account_user_links l
               JOIN rox_user u ON u.id = l.rox_user_id AND u.signup_confirmed
               LEFT JOIN handles h ON h.account_id = l.account_id AND h.state = 'active'
               WHERE l.account_id = $1"#,
        )
        .bind(account)
        .fetch_all(&mut *conn)
        .await?;

        // A handle's address counts only for the addresses deployment configures: a
        // grant in the table follows the account it was linked to, so claiming a
        // granted address later gives nothing.
        let mut login_emails: Vec<String> = Vec::new();
        let mut handle_emails: Vec<String> = Vec::new();
        for row in rows {
            let email: String = row.try_get("email")?;
            if !email.is_empty() {
                login_emails.push(email);
            }
            let handle: String = row.try_get("handle")?;
            if !handle.is_empty() {
                handle_emails.push(format!("{handle}@rox.one"));
            }
        }
        if login_emails
            .iter()
            .chain(&handle_emails)
            .any(|email| self.emails.contains(email))
        {
            return Ok(true);
        }
        if !self.reads_grants(conn).await? {
            return Ok(false);
        }
        sqlx::query_scalar(
            "SELECT EXISTS(
                SELECT 1 FROM owner_platform_admins
                WHERE revoked_at IS NULL
                  AND (account_id = $1
                       OR (account_id IS NULL AND lower(email) = ANY($2)))
            )",
        )
        .bind(account)
        .bind(&login_emails)
        .fetch_one(&mut *conn)
        .await
    }

    /// Whether `account` can open the console and nobody else can. The caller
    /// holds [`ADMIN_LOCK`], so the answer stays true until it commits.
    pub(crate) async fn is_last_admin(
        &self,
        conn: &mut PgConnection,
        account: Uuid,
    ) -> Result<bool, sqlx::Error> {
        Ok(self.can_administer(conn, account).await?
            && !self.anyone_can_administer(conn, Some(account)).await?)
    }

    /// Whether an account other than `except` can open the console. The caller
    /// holds [`ADMIN_LOCK`].
    pub(crate) async fn anyone_can_administer(
        &self,
        conn: &mut PgConnection,
        except: Option<Uuid>,
    ) -> Result<bool, sqlx::Error> {
        for account in self.named_accounts(conn).await? {
            if Some(account) != except && self.can_administer(conn, account).await? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether `account` can sign in, by the conditions of the console's
    /// `DirectSession::lock_account`, and a source admits it.
    async fn can_administer(
        &self,
        conn: &mut PgConnection,
        account: Uuid,
    ) -> Result<bool, sqlx::Error> {
        let signs_in: bool = sqlx::query_scalar(
            r#"SELECT EXISTS (
                SELECT 1
                FROM accounts a
                JOIN account_user_links l ON l.account_id = a.id AND l.is_primary
                JOIN "User" p ON p.id = l.user_profile_id AND p.rox_user_id = l.rox_user_id
                JOIN rox_user u ON u.id = l.rox_user_id AND u.signup_confirmed
                WHERE a.id = $1 AND a.status = 'active' AND NOT p."isAgent"
            )"#,
        )
        .bind(account)
        .fetch_one(&mut *conn)
        .await?;
        Ok(signs_in && self.admits(conn, account).await?)
    }

    /// Every account a source points at, usable or not. Addresses are compared as
    /// [`Self::admits`] compares them, which reads all of `rox_user`: this runs
    /// only when an administrator closes or access changes.
    async fn named_accounts(&self, conn: &mut PgConnection) -> Result<Vec<Uuid>, sqlx::Error> {
        let handles: Vec<&str> = self
            .emails
            .iter()
            .filter_map(|email| email.strip_suffix("@rox.one"))
            .collect();
        let mut accounts: Vec<Uuid> = sqlx::query_scalar(
            "SELECT l.account_id
             FROM rox_user u JOIN account_user_links l ON l.rox_user_id = u.id
             WHERE lower(u.email) = ANY($1)
             UNION
             SELECT h.account_id
             FROM handles h
             WHERE h.normalized = ANY($2) AND h.state = 'active' AND h.account_id IS NOT NULL",
        )
        .bind(&self.emails)
        .bind(&handles)
        .fetch_all(&mut *conn)
        .await?;
        accounts.extend(self.account);
        if self.reads_grants(conn).await? {
            let granted: Vec<Uuid> = sqlx::query_scalar(
                "SELECT o.account_id
                 FROM owner_platform_admins o
                 WHERE o.revoked_at IS NULL AND o.account_id IS NOT NULL
                 UNION
                 SELECT l.account_id
                 FROM owner_platform_admins o
                 JOIN rox_user u ON lower(u.email) = lower(o.email)
                 JOIN account_user_links l ON l.rox_user_id = u.id
                 WHERE o.revoked_at IS NULL AND o.account_id IS NULL",
            )
            .fetch_all(&mut *conn)
            .await?;
            accounts.extend(granted);
        }
        Ok(accounts)
    }

    async fn reads_grants(&self, conn: &mut PgConnection) -> Result<bool, sqlx::Error> {
        if !self.grants {
            return Ok(false);
        }
        sqlx::query_scalar(
            "SELECT EXISTS(
                SELECT 1 FROM information_schema.tables
                WHERE table_schema = 'public' AND table_name = 'owner_platform_admins'
            )",
        )
        .fetch_one(&mut *conn)
        .await
    }
}

/// Waits for [`ADMIN_LOCK`] and holds it until the transaction ends. No lock is
/// waited for longer than five seconds, so closures can't pile up behind the
/// console and use up the connection pool.
pub(crate) async fn lock_admins(conn: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query("SET LOCAL lock_timeout = '5s'")
        .execute(&mut *conn)
        .await?;
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(ADMIN_LOCK)
        .execute(conn)
        .await?;
    Ok(())
}

pub(crate) fn parse_account(value: Option<&str>) -> Option<Uuid> {
    Uuid::parse_str(value?.trim())
        .ok()
        .filter(|id| !id.is_nil())
}

fn parse_emails(raw: &str) -> Vec<String> {
    raw.split(',').filter_map(normalize_admin_email).collect()
}

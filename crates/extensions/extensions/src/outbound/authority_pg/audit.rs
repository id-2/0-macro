//! Audit journal in Postgres. Append only; the retention sweep is the only delete.

use super::store::PgAuthority;
use crate::domain::authority::model::AuditEntry;
use crate::domain::authority::ports::{AuditWrite, AuthorityAudit};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

/// `detail` as a JSON object of allow-listed numeric keys. The type admits no text value.
fn detail(entry: &AuditEntry) -> serde_json::Value {
    let map: serde_json::Map<String, serde_json::Value> = entry
        .detail
        .iter()
        .map(|(key, value)| ((*key).to_owned(), serde_json::Value::from(*value)))
        .collect();
    serde_json::Value::Object(map)
}

fn failed(error: sqlx::Error) -> AuditWrite {
    tracing::warn!(?error, "extension audit write failed");
    AuditWrite
}

#[async_trait]
impl AuthorityAudit for PgAuthority {
    async fn record(&self, entry: AuditEntry) -> Result<(), AuditWrite> {
        let actor: Option<&str> = entry.actor.as_ref().map(|actor| actor.as_ref());
        sqlx::query!(
            r#"INSERT INTO extension_audit
               (id, occurred_at, operation_id, actor_id, profile_id, install_id, package_id, lease_id, capability,
                decision_id, action, decision, result_code, detail)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)"#,
            Uuid::now_v7(),
            entry.occurred_at,
            entry.operation.map(|operation| operation.0),
            actor,
            entry.profile.map(|profile| profile.0),
            entry.install.map(|install| install.0),
            entry.package.as_ref().map(|package| package.as_str()),
            entry.lease.map(|lease| lease.0),
            entry.capability.map(|capability| capability.as_str()),
            entry.decision_id.map(|decision| decision.0),
            entry.action.as_str(),
            entry.decision,
            entry.result_code,
            detail(&entry)
        )
        .execute(&self.pool)
        .await
        .map_err(failed)?;
        Ok(())
    }

    async fn record_first_allow(
        &self,
        entry: AuditEntry,
        hour: DateTime<Utc>,
    ) -> Result<bool, AuditWrite> {
        let (Some(install), Some(capability)) = (entry.install, entry.capability) else {
            return Err(AuditWrite);
        };
        let actor: Option<&str> = entry.actor.as_ref().map(|actor| actor.as_ref());

        // The mark insert and the audit insert are one statement: two replicas that allow the same pair in the
        // same hour write one row between them.
        let written = sqlx::query_scalar!(
            r#"WITH mark AS (
                   INSERT INTO extension_audit_allow_marks (install_id, capability, hour)
                   VALUES ($1, $2, $3)
                   ON CONFLICT DO NOTHING
                   RETURNING install_id
               )
               INSERT INTO extension_audit
               (id, occurred_at, actor_id, profile_id, install_id, package_id, capability, decision_id, action,
                decision, detail)
               SELECT $4, $5, $6, $7, mark.install_id, $8, $2, $9, 'call', 'allow', '{}'::jsonb FROM mark
               RETURNING id"#,
            install.0,
            capability.as_str(),
            hour,
            Uuid::now_v7(),
            entry.occurred_at,
            actor,
            entry.profile.map(|profile| profile.0),
            entry.package.as_ref().map(|package| package.as_str()),
            entry.decision_id.map(|decision| decision.0)
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(failed)?;
        Ok(written.is_some())
    }
}

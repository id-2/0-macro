//! Postgres-backed [`CallerRights`] adapter over RoxDB (`"User"`, `team_user`, `entity_access`,
//! `comms_channel_participants`, `comms_messages`, `extension_profiles`, and
//! `extension_secret_bindings`).
//!
//! Every check fails closed on unknown users, malformed IDs, missing ACL rows, revoked bindings,
//! or foreign entities.

use async_trait::async_trait;
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::PgPool;
use uuid::Uuid;

use crate::domain::authority::capability::{Capability, ObjectKind, Target, host_matches};
use crate::domain::authority::model::AuthorityError;
use crate::domain::authority::ports::CallerRights;

/// Postgres implementation of [`CallerRights`] checking real RoxDB user registration, team
/// membership, profile ownership, `entity_access` ACLs, channel participation, and secret
/// binding ownership.
#[derive(Clone)]
pub struct PgCallerRights {
    pool: PgPool,
}

impl PgCallerRights {
    /// Build a [`PgCallerRights`] adapter on the host Postgres pool.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn user_exists(&self, user: &str) -> Result<bool, AuthorityError> {
        sqlx::query_scalar!(
            r#"SELECT EXISTS (SELECT 1 FROM "User" WHERE id = $1) AS "exists!""#,
            user
        )
        .fetch_one(&self.pool)
        .await
        .map_err(storage_err)
    }

    async fn is_team_member(&self, user: &str, team_id: Uuid) -> Result<bool, AuthorityError> {
        sqlx::query_scalar!(
            r#"SELECT EXISTS (
                   SELECT 1 FROM team_user WHERE user_id = $1 AND team_id = $2
               ) AS "member!""#,
            user,
            team_id
        )
        .fetch_one(&self.pool)
        .await
        .map_err(storage_err)
    }

    async fn is_team_admin(&self, user: &str, team_id: Uuid) -> Result<bool, AuthorityError> {
        sqlx::query_scalar!(
            r#"SELECT EXISTS (
                   SELECT 1 FROM team_user
                   WHERE user_id = $1 AND team_id = $2 AND team_role::text IN ('admin', 'owner')
               ) AS "admin!""#,
            user,
            team_id
        )
        .fetch_one(&self.pool)
        .await
        .map_err(storage_err)
    }

    async fn has_entity_access(
        &self,
        user: &str,
        entity_id: Uuid,
        entity_type: &str,
        require_edit: bool,
    ) -> Result<bool, AuthorityError> {
        sqlx::query_scalar!(
            r#"SELECT EXISTS (
                   SELECT 1
                   FROM entity_access ea
                   WHERE ea.entity_id = $1
                     AND ea.entity_type = $2
                     AND (
                         ea.source_id = $3
                         OR ea.source_id IN (
                             SELECT tu.team_id::text FROM team_user tu WHERE tu.user_id = $3
                         )
                         OR ea.source_id IN (
                             SELECT cp.channel_id::text
                             FROM comms_channel_participants cp
                             WHERE cp.user_id = $3 AND cp.left_at IS NULL
                         )
                     )
                     AND (NOT $4::boolean OR ea.access_level::text IN ('edit', 'owner'))
               ) AS "allowed!""#,
            entity_id,
            entity_type,
            user,
            require_edit
        )
        .fetch_one(&self.pool)
        .await
        .map_err(storage_err)
    }

    async fn has_channel_access(
        &self,
        user: &str,
        channel_id: Uuid,
    ) -> Result<bool, AuthorityError> {
        sqlx::query_scalar!(
            r#"SELECT EXISTS (
                   SELECT 1
                   FROM comms_channel_participants cp
                   WHERE cp.channel_id = $1
                     AND cp.user_id = $2
                     AND cp.left_at IS NULL
               ) AS "allowed!""#,
            channel_id,
            user
        )
        .fetch_one(&self.pool)
        .await
        .map_err(storage_err)
    }

    async fn has_message_access(
        &self,
        user: &str,
        message_id: Uuid,
        require_write: bool,
    ) -> Result<bool, AuthorityError> {
        let Some(row) = sqlx::query!(
            r#"SELECT parent_entity_type, parent_entity_id
               FROM comms_messages
               WHERE id = $1 AND deleted_at IS NULL"#,
            message_id
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(storage_err)?
        else {
            return Ok(false);
        };
        let Ok(parent_uuid) = Uuid::parse_str(&row.parent_entity_id) else {
            return Ok(false);
        };
        match row.parent_entity_type.as_str() {
            "channel" => self.has_channel_access(user, parent_uuid).await,
            "document" | "initiative" => {
                self.has_entity_access(user, parent_uuid, &row.parent_entity_type, require_write)
                    .await
            }
            _ => Ok(false),
        }
    }

    async fn has_profile_access(
        &self,
        user: &str,
        profile_id: Uuid,
        require_manage: bool,
    ) -> Result<bool, AuthorityError> {
        let row = sqlx::query!(
            r#"SELECT user_id, team_id
               FROM extension_profiles
               WHERE id = $1 AND deleted_at IS NULL"#,
            profile_id
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(storage_err)?;
        let Some(row) = row else {
            return Ok(false);
        };
        match (row.user_id, row.team_id) {
            (Some(owner), None) => Ok(owner == user),
            (None, Some(team_id)) => {
                if require_manage {
                    self.is_team_admin(user, team_id).await
                } else {
                    self.is_team_member(user, team_id).await
                }
            }
            _ => Ok(false),
        }
    }

    async fn has_secret_binding_access(
        &self,
        user: &str,
        secret_ref: &str,
        host: &str,
    ) -> Result<bool, AuthorityError> {
        let row = sqlx::query_scalar!(
            r#"SELECT allowed_hosts
               FROM extension_secret_bindings
               WHERE secret_ref = $1
                 AND owner_user_id = $2
                 AND revoked_at IS NULL"#,
            secret_ref,
            user
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(storage_err)?;
        let Some(allowed_hosts_json) = row else {
            return Ok(false);
        };
        let Ok(patterns) = serde_json::from_value::<Vec<String>>(allowed_hosts_json) else {
            return Ok(false);
        };
        let normalized = host.trim().to_ascii_lowercase();
        Ok(patterns
            .iter()
            .any(|pattern| host_matches(pattern, &normalized)))
    }
}

fn storage_err(error: sqlx::Error) -> AuthorityError {
    tracing::warn!(?error, "extension caller rights check failed");
    AuthorityError::HostUnavailable
}

fn requires_write(capability: Capability) -> bool {
    matches!(
        capability,
        Capability::TasksWrite
            | Capability::SessionsWrite
            | Capability::SessionsStart
            | Capability::SessionsLink
            | Capability::SessionsShare
            | Capability::MessagesWrite
            | Capability::ModelCall
            | Capability::DocumentsWrite
            | Capability::MemoryWrite
            | Capability::FilesWrite
            | Capability::NetworkPublish
            | Capability::ProcessLaunch
            | Capability::ComputerControl
            | Capability::ConnectionsManage
            | Capability::ProfileWrite
            | Capability::AgentsDelegate
    )
}

#[async_trait]
impl CallerRights for PgCallerRights {
    async fn holds(
        &self,
        user: &RoxUserIdStr<'_>,
        capability: Capability,
        target: &Target,
    ) -> Result<bool, AuthorityError> {
        let user_id: &str = user.as_ref();
        // Fail closed for unregistered principals / synthetic non-user identifiers.
        if !self.user_exists(user_id).await? {
            return Ok(false);
        }

        let write = requires_write(capability);

        match target {
            Target::Entity {
                object,
                id,
                project,
                team,
            } => {
                // `sessions.start` creates a new session (target id is a sentinel such as
                // `new-fork` or `new-import`); require membership in the target team and
                // read access to any enclosing project.
                if capability == Capability::SessionsStart {
                    let Some(team_id) = team else {
                        return Ok(false);
                    };
                    if !self.is_team_member(user_id, team_id.0).await? {
                        return Ok(false);
                    }
                    if let Some(project_id) = project {
                        return self
                            .has_entity_access(user_id, *project_id, "project", false)
                            .await;
                    }
                    return Ok(true);
                }

                // Team-scoped `runtimes.read` projection (`workspace.rs:runtimes_status`).
                if capability == Capability::RuntimesRead
                    && project.is_none()
                    && let Some(team_id) = team
                    && id == &team_id.0.to_string()
                {
                    return self.is_team_member(user_id, team_id.0).await;
                }

                // Profile read/write checks personal ownership or team membership/admin role.
                if matches!(
                    capability,
                    Capability::ProfileRead | Capability::ProfileWrite
                ) {
                    if let Ok(profile_uuid) = Uuid::parse_str(id)
                        && self
                            .has_profile_access(user_id, profile_uuid, write)
                            .await?
                    {
                        return Ok(true);
                    }
                    if let Some(team_id) = team {
                        return if write {
                            self.is_team_admin(user_id, team_id.0).await
                        } else {
                            self.is_team_member(user_id, team_id.0).await
                        };
                    }
                    return Ok(false);
                }

                // File/attachment entities authorize via their enclosing project, team, or document.
                if *object == ObjectKind::File {
                    if let Some(project_id) = project {
                        return self
                            .has_entity_access(user_id, *project_id, "project", write)
                            .await;
                    }
                    if let Ok(doc_uuid) = Uuid::parse_str(id)
                        && self
                            .has_entity_access(user_id, doc_uuid, "document", write)
                            .await?
                    {
                        return Ok(true);
                    }
                    if let Some(team_id) = team {
                        return self.is_team_member(user_id, team_id.0).await;
                    }
                    return Ok(false);
                }

                // All concrete Rox entities carry a UUID primary key; fail closed otherwise.
                let Ok(entity_uuid) = Uuid::parse_str(id) else {
                    return Ok(false);
                };

                match object {
                    ObjectKind::Task | ObjectKind::Document => {
                        self.has_entity_access(user_id, entity_uuid, "document", write)
                            .await
                    }
                    ObjectKind::Project => {
                        self.has_entity_access(user_id, entity_uuid, "project", write)
                            .await
                    }
                    ObjectKind::AgentSession => {
                        if self
                            .has_entity_access(user_id, entity_uuid, "agent_session", write)
                            .await?
                        {
                            Ok(true)
                        } else {
                            sqlx::query_scalar::<_, bool>(
                                "SELECT EXISTS (SELECT 1 FROM agent_session WHERE id = $1 AND owner_id = $2)",
                            )
                            .bind(entity_uuid)
                            .bind(user_id)
                            .fetch_one(&self.pool)
                            .await
                            .map_err(storage_err)
                        }
                    }
                    ObjectKind::EmailThread => {
                        self.has_entity_access(user_id, entity_uuid, "email_thread", write)
                            .await
                    }
                    ObjectKind::Channel => self.has_channel_access(user_id, entity_uuid).await,
                    ObjectKind::Message => {
                        self.has_message_access(user_id, entity_uuid, write).await
                    }
                    ObjectKind::File => Ok(false),
                }
            }
            Target::Machine { id } => {
                self.has_entity_access(user_id, id.as_uuid(), "harness", write)
                    .await
            }
            Target::SecretOp {
                secret_ref,
                host,
                port,
                ..
            } => {
                if capability != Capability::SecretsUse || *port == 0 {
                    return Ok(false);
                }
                self.has_secret_binding_access(user_id, secret_ref, host)
                    .await
            }
            Target::Host { host, port } => Ok(capability == Capability::NetworkConnect
                && !host.trim().is_empty()
                && *port > 0),
            Target::Connection { slug } => Ok(matches!(
                capability,
                Capability::ConnectionsUse | Capability::ConnectionsManage
            ) && !slug.trim().is_empty()),
            Target::CuratorQueue => Ok(capability == Capability::CatalogPropose),
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::domain::authority::ids::TeamId;
    use harness_id::HarnessId;
    use rox_db_migrator::ROX_DB_MIGRATIONS;

    const ALICE: &str = "macro|alice-rights@example.com";
    const BOB: &str = "macro|bob-rights@example.com";
    const STRANGER: &str = "macro|stranger-rights@example.com";

    fn uid(raw: &str) -> RoxUserIdStr<'static> {
        RoxUserIdStr::try_from(raw.to_owned()).expect("valid user id")
    }

    async fn insert_user(pool: &PgPool, id: &str, n: u128) {
        let rox_user_id = Uuid::from_u128(0x0194_a000_0000_7000_8000_0000_0000_0000 + n);
        let email = id.trim_start_matches("macro|");
        sqlx::query!(
            r#"INSERT INTO rox_user (id, username, email, stripe_customer_id)
               VALUES ($1, $2, $2, $3)"#,
            rox_user_id,
            email,
            format!("cus_rights_{n}")
        )
        .execute(pool)
        .await
        .unwrap();
        sqlx::query!(
            r#"INSERT INTO "User" (id, email, rox_user_id) VALUES ($1, $2, $3)"#,
            id,
            email,
            rox_user_id
        )
        .execute(pool)
        .await
        .unwrap();
    }

    async fn insert_team(pool: &PgPool, team_id: Uuid, owner: &str, members: &[(&str, &str)]) {
        sqlx::query!(
            r#"INSERT INTO team (id, name, owner_id) VALUES ($1, 'RightsTeam', $2)"#,
            team_id,
            owner
        )
        .execute(pool)
        .await
        .unwrap();
        for (user, role) in members {
            sqlx::query!(
                r#"INSERT INTO team_user (user_id, team_id, team_role)
                   VALUES ($1, $2, $3::text::team_role)"#,
                *user,
                team_id,
                *role
            )
            .execute(pool)
            .await
            .unwrap();
        }
    }

    async fn grant_entity(
        pool: &PgPool,
        entity_id: Uuid,
        entity_type: &str,
        source_id: &str,
        source_type: &str,
        level: &str,
    ) {
        sqlx::query!(
            r#"INSERT INTO entity_access (entity_id, entity_type, source_id, source_type, access_level)
               VALUES ($1, $2, $3, $4::text::entity_access_source_type, $5::text::"AccessLevel")"#,
            entity_id,
            entity_type,
            source_id,
            source_type,
            level
        )
        .execute(pool)
        .await
        .unwrap();
    }

    #[sqlx::test(migrations = "../../rox_db/rox_db_client/migrations")]
    async fn enforces_direct_team_secret_harness_and_fails_closed_on_foreign_entities(
        pool: PgPool,
    ) {
        let _ = &ROX_DB_MIGRATIONS;
        insert_user(&pool, ALICE, 1).await;
        insert_user(&pool, BOB, 2).await;

        let team_id = Uuid::now_v7();
        insert_team(&pool, team_id, ALICE, &[(ALICE, "owner"), (BOB, "member")]).await;

        let doc_view_only = Uuid::now_v7();
        let doc_team_edit = Uuid::now_v7();
        let harness_uuid = Uuid::now_v7();
        grant_entity(&pool, doc_view_only, "document", ALICE, "user", "view").await;
        grant_entity(
            &pool,
            doc_team_edit,
            "document",
            &team_id.to_string(),
            "team",
            "edit",
        )
        .await;
        grant_entity(&pool, harness_uuid, "harness", ALICE, "user", "owner").await;

        sqlx::query!(
            r#"INSERT INTO extension_secret_bindings
               (secret_ref, owner_user_id, profile_id, provider_hint, allowed_hosts)
               VALUES ($1, $2, $3, 'deepseek', '["api.deepseek.com"]'::jsonb)"#,
            "sec_alice_1",
            ALICE,
            Uuid::now_v7()
        )
        .execute(&pool)
        .await
        .unwrap();

        let rights = PgCallerRights::new(pool.clone());

        // 1. Direct view-only grant: read allowed, write denied, foreign user denied.
        let view_target = Target::Entity {
            object: ObjectKind::Document,
            id: doc_view_only.to_string(),
            project: None,
            team: None,
        };
        assert!(
            rights
                .holds(&uid(ALICE), Capability::DocumentsRead, &view_target)
                .await
                .unwrap()
        );
        assert!(
            !rights
                .holds(&uid(ALICE), Capability::DocumentsWrite, &view_target)
                .await
                .unwrap()
        );
        assert!(
            !rights
                .holds(&uid(BOB), Capability::DocumentsRead, &view_target)
                .await
                .unwrap()
        );

        // 2. Team-inherited edit grant: both ALICE and BOB can read and write; unregistered user denied.
        let team_doc_target = Target::Entity {
            object: ObjectKind::Task,
            id: doc_team_edit.to_string(),
            project: None,
            team: Some(TeamId(team_id)),
        };
        assert!(
            rights
                .holds(&uid(BOB), Capability::TasksWrite, &team_doc_target)
                .await
                .unwrap()
        );
        assert!(
            !rights
                .holds(&uid(STRANGER), Capability::TasksRead, &team_doc_target)
                .await
                .unwrap()
        );

        // 3. Harness machine access: owner allowed, foreign member denied.
        let machine = Target::Machine {
            id: HarnessId::new_from_uuid(harness_uuid),
        };
        assert!(
            rights
                .holds(&uid(ALICE), Capability::ProcessLaunch, &machine)
                .await
                .unwrap()
        );
        assert!(
            !rights
                .holds(&uid(BOB), Capability::ProcessLaunch, &machine)
                .await
                .unwrap()
        );

        // 4. Secret binding ownership + host allowlist.
        let secret_ok = Target::SecretOp {
            secret_ref: "sec_alice_1".to_owned(),
            host: "api.deepseek.com".to_owned(),
            port: 443,
            operation: "balance".to_owned(),
        };
        let secret_bad_host = Target::SecretOp {
            secret_ref: "sec_alice_1".to_owned(),
            host: "evil.example.com".to_owned(),
            port: 443,
            operation: "balance".to_owned(),
        };
        assert!(
            rights
                .holds(&uid(ALICE), Capability::SecretsUse, &secret_ok)
                .await
                .unwrap()
        );
        assert!(
            !rights
                .holds(&uid(BOB), Capability::SecretsUse, &secret_ok)
                .await
                .unwrap()
        );
        assert!(
            !rights
                .holds(&uid(ALICE), Capability::SecretsUse, &secret_bad_host)
                .await
                .unwrap()
        );

        // 5. CuratorQueue: registered user allowed for CatalogPropose, unregistered user denied.
        assert!(
            rights
                .holds(
                    &uid(ALICE),
                    Capability::CatalogPropose,
                    &Target::CuratorQueue
                )
                .await
                .unwrap()
        );
        assert!(
            !rights
                .holds(
                    &uid(STRANGER),
                    Capability::CatalogPropose,
                    &Target::CuratorQueue
                )
                .await
                .unwrap()
        );
    }
}

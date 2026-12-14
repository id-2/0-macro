//! PostgreSQL persistence adapter for personal calendar shares and public links.

use calendar_events_core::{
    models::{EventStatus, EventTransparency, EventType, EventVisibility},
    sharing::{
        CalendarShare, CalendarShareRole, CalendarShareStatus, CalendarSharingError,
        CalendarSharingRepository, OwnedCalendarMeta, PublicCalendarLink, RawSharedOccurrence,
    },
};
use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

/// PostgreSQL implementation of [`CalendarSharingRepository`].
#[derive(Clone)]
pub struct PgCalendarSharingRepository {
    pool: PgPool,
}

impl PgCalendarSharingRepository {
    /// Create a sharing repository backed by `pool`.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn db_err(error: sqlx::Error) -> CalendarSharingError {
    CalendarSharingError::Internal(error.to_string())
}

#[derive(FromRow)]
struct OwnedCalendarRow {
    calendar_id: Uuid,
    calendar_name: String,
    owner_user_id: String,
}

#[derive(FromRow)]
struct ShareRow {
    id: Uuid,
    calendar_id: Uuid,
    calendar_name: String,
    calendar_color: Option<String>,
    calendar_time_zone: Option<String>,
    owner_user_id: String,
    owner_email: Option<String>,
    recipient_email: String,
    recipient_user_id: Option<String>,
    role: String,
    status: String,
    invite_token: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl TryFrom<ShareRow> for CalendarShare {
    type Error = CalendarSharingError;

    fn try_from(row: ShareRow) -> Result<Self, Self::Error> {
        let role = CalendarShareRole::parse(&row.role)
            .ok_or_else(|| CalendarSharingError::Internal(format!("invalid role: {}", row.role)))?;
        let status = CalendarShareStatus::parse(&row.status).ok_or_else(|| {
            CalendarSharingError::Internal(format!("invalid status: {}", row.status))
        })?;
        Ok(Self {
            id: row.id,
            calendar_id: row.calendar_id,
            calendar_name: row.calendar_name,
            calendar_color: row.calendar_color,
            calendar_time_zone: row.calendar_time_zone,
            owner_user_id: row.owner_user_id,
            owner_email: row.owner_email,
            recipient_email: row.recipient_email,
            recipient_user_id: row.recipient_user_id,
            role,
            status,
            invite_token: row.invite_token,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }
}

#[derive(FromRow)]
struct PublicLinkRow {
    id: Uuid,
    calendar_id: Uuid,
    calendar_name: String,
    calendar_color: Option<String>,
    calendar_time_zone: Option<String>,
    owner_user_id: String,
    token: String,
    enabled: bool,
    show_event_titles: bool,
    booking_profile_id: Option<Uuid>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<PublicLinkRow> for PublicCalendarLink {
    fn from(row: PublicLinkRow) -> Self {
        Self {
            id: row.id,
            calendar_id: row.calendar_id,
            calendar_name: row.calendar_name,
            calendar_color: row.calendar_color,
            calendar_time_zone: row.calendar_time_zone,
            owner_user_id: row.owner_user_id,
            token: row.token,
            enabled: row.enabled,
            show_event_titles: row.show_event_titles,
            booking_profile_id: row.booking_profile_id,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

#[derive(FromRow)]
struct RawOccurrenceRow {
    event_id: Uuid,
    occurrence_key: String,
    calendar_id: Uuid,
    starts_at: Option<DateTime<Utc>>,
    ends_at: Option<DateTime<Utc>>,
    start_date: Option<NaiveDate>,
    end_date: Option<NaiveDate>,
    title: String,
    description: Option<String>,
    location: Option<String>,
    visibility: String,
    transparency: String,
    event_type: String,
    status: String,
}

fn parse_visibility(value: &str) -> EventVisibility {
    match value {
        "public" => EventVisibility::Public,
        "private" => EventVisibility::Private,
        "confidential" => EventVisibility::Confidential,
        _ => EventVisibility::Default,
    }
}

fn parse_transparency(value: &str) -> EventTransparency {
    match value {
        "transparent" => EventTransparency::Transparent,
        _ => EventTransparency::Opaque,
    }
}

fn parse_event_type(value: &str) -> EventType {
    match value {
        "out_of_office" => EventType::OutOfOffice,
        "focus_time" => EventType::FocusTime,
        "working_location" => EventType::WorkingLocation,
        "birthday" => EventType::Birthday,
        "from_gmail" => EventType::FromGmail,
        _ => EventType::Default,
    }
}

fn parse_status(value: &str) -> EventStatus {
    match value {
        "tentative" => EventStatus::Tentative,
        "cancelled" => EventStatus::Cancelled,
        _ => EventStatus::Confirmed,
    }
}

const SHARE_SELECT: &str = r#"
SELECT
    s.id,
    s.calendar_id,
    c.name AS calendar_name,
    c.color AS calendar_color,
    c.time_zone AS calendar_time_zone,
    s.owner_user_id,
    COALESCE(el.email_address::text, owner_u.email::text) AS owner_email,
    s.recipient_email,
    s.recipient_user_id,
    s.role,
    s.status,
    s.invite_token,
    s.created_at,
    s.updated_at
FROM calendar_shares s
JOIN calendars c ON c.id = s.calendar_id
JOIN calendar_accounts ca ON ca.id = c.account_id
LEFT JOIN email_links el ON el.id = ca.email_link_id
LEFT JOIN "User" owner_u ON owner_u.id = s.owner_user_id
"#;

const PUBLIC_LINK_SELECT: &str = r#"
SELECT
    l.id,
    l.calendar_id,
    c.name AS calendar_name,
    c.color AS calendar_color,
    c.time_zone AS calendar_time_zone,
    l.owner_user_id,
    l.token,
    l.enabled,
    l.show_event_titles,
    sp.id AS booking_profile_id,
    l.created_at,
    l.updated_at
FROM calendar_public_links l
JOIN calendars c ON c.id = l.calendar_id
LEFT JOIN scheduling_profile sp ON sp.user_id = l.owner_user_id AND sp.team_id IS NULL
"#;

impl CalendarSharingRepository for PgCalendarSharingRepository {
    async fn owned_calendar(
        &self,
        owner_user_id: &str,
        calendar_id: Uuid,
    ) -> Result<Option<OwnedCalendarMeta>, CalendarSharingError> {
        let row = sqlx::query_as::<_, OwnedCalendarRow>(
            r#"
            SELECT
                c.id AS calendar_id,
                c.name AS calendar_name,
                el.rox_id AS owner_user_id
            FROM calendars c
            JOIN calendar_accounts ca ON ca.id = c.account_id
            JOIN email_links el ON el.id = ca.email_link_id
            WHERE c.id = $1
              AND NOT c.is_deleted
              AND el.deleting_at IS NULL
              AND el.rox_id = $2
            LIMIT 1
            "#,
        )
        .bind(calendar_id)
        .bind(owner_user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        Ok(row.map(|r| OwnedCalendarMeta {
            calendar_id: r.calendar_id,
            calendar_name: r.calendar_name,
            owner_user_id: r.owner_user_id,
        }))
    }

    async fn user_emails(&self, user_id: &str) -> Result<Vec<String>, CalendarSharingError> {
        let rows: Vec<(String,)> = sqlx::query_as(
            r#"
            SELECT DISTINCT lower(email) AS email
            FROM (
                SELECT email_address::text AS email
                FROM email_links
                WHERE rox_id = $1
                  AND deleting_at IS NULL
                UNION ALL
                SELECT email::text AS email
                FROM "User"
                WHERE id = $1
            ) emails
            WHERE email IS NOT NULL AND length(trim(email)) > 0
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        Ok(rows.into_iter().map(|(email,)| email).collect())
    }

    async fn resolve_user_id_by_email(
        &self,
        normalized_email: &str,
    ) -> Result<Option<String>, CalendarSharingError> {
        let row: Option<(String,)> = sqlx::query_as(
            r#"
            SELECT rox_id
            FROM (
                SELECT rox_id, 1 AS priority
                FROM email_links
                WHERE lower(email_address::text) = $1
                  AND deleting_at IS NULL
                UNION ALL
                SELECT id AS rox_id, 2 AS priority
                FROM "User"
                WHERE lower(email::text) = $1
            ) matches
            ORDER BY priority ASC
            LIMIT 1
            "#,
        )
        .bind(normalized_email)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        Ok(row.map(|(id,)| id))
    }

    async fn personal_booking_profile_id(
        &self,
        owner_user_id: &str,
    ) -> Result<Option<Uuid>, CalendarSharingError> {
        let row: Option<(Uuid,)> = sqlx::query_as(
            r#"
            SELECT id
            FROM scheduling_profile
            WHERE user_id = $1
              AND team_id IS NULL
            LIMIT 1
            "#,
        )
        .bind(owner_user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        Ok(row.map(|(id,)| id))
    }

    async fn list_shares_for_calendar(
        &self,
        calendar_id: Uuid,
    ) -> Result<Vec<CalendarShare>, CalendarSharingError> {
        let sql = format!(
            "{SHARE_SELECT} WHERE s.calendar_id = $1 AND s.status <> 'revoked' AND NOT c.is_deleted ORDER BY s.created_at ASC"
        );
        let rows = sqlx::query_as::<_, ShareRow>(&sql)
            .bind(calendar_id)
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?;
        rows.into_iter().map(TryInto::try_into).collect()
    }

    async fn get_share(
        &self,
        share_id: Uuid,
    ) -> Result<Option<CalendarShare>, CalendarSharingError> {
        let sql = format!("{SHARE_SELECT} WHERE s.id = $1 AND NOT c.is_deleted LIMIT 1");
        let row = sqlx::query_as::<_, ShareRow>(&sql)
            .bind(share_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        row.map(TryInto::try_into).transpose()
    }

    async fn get_share_by_token(
        &self,
        invite_token: &str,
    ) -> Result<Option<CalendarShare>, CalendarSharingError> {
        let sql = format!(
            "{SHARE_SELECT} WHERE s.invite_token = $1 AND s.status <> 'revoked' AND NOT c.is_deleted LIMIT 1"
        );
        let row = sqlx::query_as::<_, ShareRow>(&sql)
            .bind(invite_token)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        row.map(TryInto::try_into).transpose()
    }

    async fn upsert_share(
        &self,
        calendar_id: Uuid,
        owner_user_id: &str,
        recipient_email: &str,
        recipient_user_id: Option<&str>,
        role: CalendarShareRole,
        invite_token: &str,
    ) -> Result<CalendarShare, CalendarSharingError> {
        let existing_id: Option<(Uuid,)> = sqlx::query_as(
            r#"
            SELECT id
            FROM calendar_shares
            WHERE calendar_id = $1
              AND lower(recipient_email) = lower($2)
              AND status <> 'revoked'
            LIMIT 1
            "#,
        )
        .bind(calendar_id)
        .bind(recipient_email)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        let share_id = if let Some((id,)) = existing_id {
            sqlx::query(
                r#"
                UPDATE calendar_shares
                SET role = $2,
                    recipient_user_id = COALESCE($3, recipient_user_id),
                    updated_at = now()
                WHERE id = $1
                "#,
            )
            .bind(id)
            .bind(role.as_str())
            .bind(recipient_user_id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
            id
        } else {
            let (id,): (Uuid,) = sqlx::query_as(
                r#"
                INSERT INTO calendar_shares (
                    calendar_id,
                    owner_user_id,
                    recipient_email,
                    recipient_user_id,
                    role,
                    status,
                    invite_token
                )
                VALUES ($1, $2, $3, $4, $5, 'pending', $6)
                RETURNING id
                "#,
            )
            .bind(calendar_id)
            .bind(owner_user_id)
            .bind(recipient_email)
            .bind(recipient_user_id)
            .bind(role.as_str())
            .bind(invite_token)
            .fetch_one(&self.pool)
            .await
            .map_err(db_err)?;
            id
        };

        self.get_share(share_id)
            .await?
            .ok_or(CalendarSharingError::NotFound)
    }

    async fn update_share_role(
        &self,
        share_id: Uuid,
        role: CalendarShareRole,
    ) -> Result<Option<CalendarShare>, CalendarSharingError> {
        let updated = sqlx::query(
            r#"
            UPDATE calendar_shares
            SET role = $2, updated_at = now()
            WHERE id = $1 AND status <> 'revoked'
            "#,
        )
        .bind(share_id)
        .bind(role.as_str())
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        if updated.rows_affected() == 0 {
            return Ok(None);
        }
        self.get_share(share_id).await
    }

    async fn mark_share_accepted(
        &self,
        share_id: Uuid,
        recipient_user_id: &str,
    ) -> Result<Option<CalendarShare>, CalendarSharingError> {
        let updated = sqlx::query(
            r#"
            UPDATE calendar_shares
            SET status = 'accepted',
                recipient_user_id = $2,
                updated_at = now()
            WHERE id = $1 AND status <> 'revoked'
            "#,
        )
        .bind(share_id)
        .bind(recipient_user_id)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        if updated.rows_affected() == 0 {
            return Ok(None);
        }
        self.get_share(share_id).await
    }

    async fn mark_share_revoked(&self, share_id: Uuid) -> Result<bool, CalendarSharingError> {
        let updated = sqlx::query(
            r#"
            UPDATE calendar_shares
            SET status = 'revoked', updated_at = now()
            WHERE id = $1 AND status <> 'revoked'
            "#,
        )
        .bind(share_id)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(updated.rows_affected() > 0)
    }

    async fn list_incoming_shares(
        &self,
        user_id: &str,
        emails: &[String],
    ) -> Result<Vec<CalendarShare>, CalendarSharingError> {
        let sql = format!(
            "{SHARE_SELECT} WHERE s.status <> 'revoked' AND NOT c.is_deleted AND s.owner_user_id <> $1 AND (s.recipient_user_id = $1 OR lower(s.recipient_email) = ANY($2)) ORDER BY (s.status = 'pending') DESC, s.created_at DESC"
        );
        let rows = sqlx::query_as::<_, ShareRow>(&sql)
            .bind(user_id)
            .bind(emails)
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?;
        rows.into_iter().map(TryInto::try_into).collect()
    }

    async fn get_public_link_for_calendar(
        &self,
        calendar_id: Uuid,
    ) -> Result<Option<PublicCalendarLink>, CalendarSharingError> {
        let sql =
            format!("{PUBLIC_LINK_SELECT} WHERE l.calendar_id = $1 AND NOT c.is_deleted LIMIT 1");
        let row = sqlx::query_as::<_, PublicLinkRow>(&sql)
            .bind(calendar_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(row.map(Into::into))
    }

    async fn get_enabled_public_link_by_token(
        &self,
        token: &str,
    ) -> Result<Option<PublicCalendarLink>, CalendarSharingError> {
        let sql = format!(
            "{PUBLIC_LINK_SELECT} WHERE l.token = $1 AND l.enabled = true AND NOT c.is_deleted LIMIT 1"
        );
        let row = sqlx::query_as::<_, PublicLinkRow>(&sql)
            .bind(token)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(row.map(Into::into))
    }

    async fn upsert_public_link(
        &self,
        calendar_id: Uuid,
        owner_user_id: &str,
        token: &str,
        enabled: bool,
        show_event_titles: bool,
        regenerate_token: bool,
    ) -> Result<PublicCalendarLink, CalendarSharingError> {
        sqlx::query(
            r#"
            INSERT INTO calendar_public_links (
                calendar_id,
                owner_user_id,
                token,
                enabled,
                show_event_titles
            )
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (calendar_id) DO UPDATE
            SET enabled = EXCLUDED.enabled,
                show_event_titles = EXCLUDED.show_event_titles,
                token = CASE WHEN $6 THEN EXCLUDED.token ELSE calendar_public_links.token END,
                updated_at = now()
            "#,
        )
        .bind(calendar_id)
        .bind(owner_user_id)
        .bind(token)
        .bind(enabled)
        .bind(show_event_titles)
        .bind(regenerate_token)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;

        self.get_public_link_for_calendar(calendar_id)
            .await?
            .ok_or(CalendarSharingError::NotFound)
    }

    async fn delete_public_link(&self, calendar_id: Uuid) -> Result<bool, CalendarSharingError> {
        let deleted = sqlx::query("DELETE FROM calendar_public_links WHERE calendar_id = $1")
            .bind(calendar_id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(deleted.rows_affected() > 0)
    }

    async fn list_raw_occurrences_for_calendar(
        &self,
        calendar_id: Uuid,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<Vec<RawSharedOccurrence>, CalendarSharingError> {
        let start_date = start.date_naive();
        let end_date = end.date_naive() + chrono::Duration::days(1);
        let rows = sqlx::query_as::<_, RawOccurrenceRow>(
            r#"
            SELECT DISTINCT ON (occ.event_id, occ.occurrence_key)
                occ.event_id,
                occ.occurrence_key,
                src.calendar_id,
                occ.starts_at,
                occ.ends_at,
                occ.start_date,
                occ.end_date,
                COALESCE(ov.title, ev.title, src.title, '') AS title,
                COALESCE(ov.description, ev.description, src.description) AS description,
                COALESCE(ov.location, ev.location, src.location) AS location,
                CASE
                    WHEN ev.visibility IN ('private', 'confidential') THEN ev.visibility
                    WHEN src.visibility IN ('private', 'confidential') THEN src.visibility
                    ELSE COALESCE(ev.visibility, src.visibility, 'default')
                END AS visibility,
                COALESCE(ev.transparency, src.transparency, 'opaque') AS transparency,
                COALESCE(ev.event_type, src.event_type, 'default') AS event_type,
                COALESCE(ov.status, ev.status, 'confirmed') AS status
            FROM calendar_event_sources src
            JOIN calendar_events ev ON ev.id = src.event_id
            JOIN calendar_event_occurrences occ ON occ.event_id = ev.id
            LEFT JOIN calendar_event_overrides ov
                ON ov.event_id = occ.event_id
               AND ov.recurrence_id = occ.recurrence_id
            WHERE src.calendar_id = $1
              AND NOT occ.is_cancelled
              AND ev.status <> 'cancelled'
              AND (
                    occ.timed_span && tstzrange($2, $3, '[)')
                    OR (occ.starts_at = occ.ends_at AND occ.starts_at >= $2 AND occ.starts_at < $3)
                    OR occ.day_span && daterange($4, $5, '[)')
              )
            ORDER BY
                occ.event_id,
                occ.occurrence_key,
                COALESCE(occ.starts_at, occ.start_date::timestamp AT TIME ZONE 'UTC')
            LIMIT 2000
            "#,
        )
        .bind(calendar_id)
        .bind(start)
        .bind(end)
        .bind(start_date)
        .bind(end_date)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        let mut items: Vec<RawSharedOccurrence> = rows
            .into_iter()
            .map(|r| RawSharedOccurrence {
                event_id: r.event_id,
                occurrence_key: r.occurrence_key,
                calendar_id: r.calendar_id,
                starts_at: r.starts_at,
                ends_at: r.ends_at,
                start_date: r.start_date,
                end_date: r.end_date,
                title: r.title,
                description: r.description,
                location: r.location,
                visibility: parse_visibility(&r.visibility),
                transparency: parse_transparency(&r.transparency),
                event_type: parse_event_type(&r.event_type),
                status: parse_status(&r.status),
            })
            .collect();
        items.sort_by_key(|item| {
            item.starts_at.unwrap_or_else(|| {
                item.start_date
                    .and_then(|d| d.and_hms_opt(0, 0, 0))
                    .map(|dt| dt.and_utc())
                    .unwrap_or(start)
            })
        });
        Ok(items)
    }

    async fn event_privacy_on_calendar(
        &self,
        event_id: Uuid,
        calendar_id: Uuid,
    ) -> Result<Option<bool>, CalendarSharingError> {
        let row: Option<(bool,)> = sqlx::query_as(
            r#"
            SELECT (
                ev.visibility IN ('private', 'confidential')
                OR COALESCE(src.visibility, 'default') IN ('private', 'confidential')
            ) AS is_private
            FROM calendar_event_sources src
            JOIN calendar_events ev ON ev.id = src.event_id
            WHERE src.event_id = $1
              AND src.calendar_id = $2
              AND ev.status <> 'cancelled'
            LIMIT 1
            "#,
        )
        .bind(event_id)
        .bind(calendar_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(row.map(|(is_private,)| is_private))
    }
}

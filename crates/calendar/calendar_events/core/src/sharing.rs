//! Personal calendar sharing (`free_busy` / `view` / `edit`) and public calendar links.
//!
//! Enforces strict server-side disclosure boundaries:
//! - Public calendar links default to busy/free blocks only (`show_event_titles = false`).
//! - Even when `show_event_titles = true`, private/confidential events remain masked as busy,
//!   and descriptions, locations, and attendees are never disclosed publicly.
//! - Personal shares require acceptance before occurrences are returned, and only `edit`
//!   shares authorize calendar writes.

#[cfg(test)]
mod test;

use std::future::Future;

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::models::{EventStatus, EventTransparency, EventType, EventVisibility};

/// Access role granted by a personal calendar share.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum CalendarShareRole {
    /// Only occupied intervals without event titles or metadata.
    FreeBusy,
    /// Full read-only visibility of non-private event details.
    View,
    /// Read and write access (create, edit, and delete events on the calendar).
    Edit,
}

impl CalendarShareRole {
    /// Database representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FreeBusy => "free_busy",
            Self::View => "view",
            Self::Edit => "edit",
        }
    }

    /// Parse from the database representation.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "free_busy" => Some(Self::FreeBusy),
            "view" => Some(Self::View),
            "edit" => Some(Self::Edit),
            _ => None,
        }
    }
}

/// Lifecycle state of a personal calendar share.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum CalendarShareStatus {
    /// Invited by the owner, awaiting acceptance by the recipient.
    Pending,
    /// Added to the recipient's Rox calendar list.
    Accepted,
    /// Revoked by the owner or removed by the recipient.
    Revoked,
}

impl CalendarShareStatus {
    /// Database representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Accepted => "accepted",
            Self::Revoked => "revoked",
        }
    }

    /// Parse from the database representation.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "pending" => Some(Self::Pending),
            "accepted" => Some(Self::Accepted),
            "revoked" => Some(Self::Revoked),
            _ => None,
        }
    }
}

/// One personal calendar share record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct CalendarShare {
    /// Share identifier.
    pub id: Uuid,
    /// Shared calendar identifier.
    pub calendar_id: Uuid,
    /// Display name of the shared calendar.
    pub calendar_name: String,
    /// Optional hex color of the shared calendar.
    pub calendar_color: Option<String>,
    /// Optional IANA time zone of the shared calendar.
    pub calendar_time_zone: Option<String>,
    /// Owner's Rox user identifier.
    pub owner_user_id: String,
    /// Owner's primary email address for display.
    pub owner_email: Option<String>,
    /// Lowercased recipient email address.
    pub recipient_email: String,
    /// Resolved recipient Rox user identifier, if known.
    pub recipient_user_id: Option<String>,
    /// Granted permission level.
    pub role: CalendarShareRole,
    /// Invitation status.
    pub status: CalendarShareStatus,
    /// Opaque token used in direct invite acceptance links.
    pub invite_token: String,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last modification timestamp.
    pub updated_at: DateTime<Utc>,
}

/// Public read-only calendar link configuration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct PublicCalendarLink {
    /// Public link record identifier.
    pub id: Uuid,
    /// Calendar exposed by this link.
    pub calendar_id: Uuid,
    /// Display name of the exposed calendar.
    pub calendar_name: String,
    /// Optional hex color of the exposed calendar.
    pub calendar_color: Option<String>,
    /// Optional IANA time zone of the exposed calendar.
    pub calendar_time_zone: Option<String>,
    /// Owner's Rox user identifier.
    pub owner_user_id: String,
    /// Unguessable public URL token.
    pub token: String,
    /// Whether the link is currently active.
    pub enabled: bool,
    /// When false (default), guests see only busy/free blocks without event titles.
    pub show_event_titles: bool,
    /// Optional personal scheduling profile ID for the cal.com-style booking link CTA.
    pub booking_profile_id: Option<Uuid>,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last modification timestamp.
    pub updated_at: DateTime<Utc>,
}

/// Complete sharing configuration for an owner's calendar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct CalendarShareSettings {
    /// Calendar identifier.
    pub calendar_id: Uuid,
    /// Calendar display name.
    pub calendar_name: String,
    /// Active (pending or accepted) personal shares.
    pub shares: Vec<CalendarShare>,
    /// Public link settings, if created.
    pub public_link: Option<PublicCalendarLink>,
    /// Owner's personal booking profile ID, if configured.
    pub booking_profile_id: Option<Uuid>,
}

/// Unmasked calendar occurrence loaded from storage before policy projection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawSharedOccurrence {
    /// Stable event identifier.
    pub event_id: Uuid,
    /// Stable occurrence key within the event.
    pub occurrence_key: String,
    /// Calendar containing the event.
    pub calendar_id: Uuid,
    /// Inclusive timed start.
    pub starts_at: Option<DateTime<Utc>>,
    /// Exclusive timed end.
    pub ends_at: Option<DateTime<Utc>>,
    /// Inclusive all-day start date.
    pub start_date: Option<NaiveDate>,
    /// Exclusive all-day end date.
    pub end_date: Option<NaiveDate>,
    /// Event title before privacy masking.
    pub title: String,
    /// Event description before privacy masking.
    pub description: Option<String>,
    /// Event location before privacy masking.
    pub location: Option<String>,
    /// Effective event visibility.
    pub visibility: EventVisibility,
    /// Effective event busy/free transparency.
    pub transparency: EventTransparency,
    /// Event type classification.
    pub event_type: EventType,
    /// Effective event status.
    pub status: EventStatus,
}

/// Projected occurrence safe to send to a shared or public viewer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct SharedCalendarOccurrence {
    /// Event identifier (for public busy-only views, opaque per occurrence).
    pub event_id: Uuid,
    /// Stable occurrence key.
    pub occurrence_key: String,
    /// Calendar identifier.
    pub calendar_id: Uuid,
    /// Inclusive timed start.
    pub starts_at: Option<DateTime<Utc>>,
    /// Exclusive timed end.
    pub ends_at: Option<DateTime<Utc>>,
    /// Inclusive all-day start date.
    pub start_date: Option<NaiveDate>,
    /// Exclusive all-day end date.
    pub end_date: Option<NaiveDate>,
    /// Visible title, or `None` when masked to busy-only.
    pub title: Option<String>,
    /// Visible description, or `None` when masked or public.
    pub description: Option<String>,
    /// Visible location, or `None` when masked or public.
    pub location: Option<String>,
    /// True when the viewer is only allowed to see busy/free timing.
    pub is_busy_only: bool,
    /// True when the authenticated viewer may edit or delete this event.
    pub can_edit: bool,
}

/// Public calendar feed returned for an active public share token.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct PublicCalendarFeed {
    /// Calendar display name.
    pub calendar_name: String,
    /// Optional hex color.
    pub calendar_color: Option<String>,
    /// Optional IANA time zone.
    pub calendar_time_zone: Option<String>,
    /// Whether non-private event titles are enabled on this public link.
    pub show_event_titles: bool,
    /// Owner's booking profile ID when a public booking link is available.
    pub booking_profile_id: Option<Uuid>,
    /// Projected occurrences in the requested window.
    pub occurrences: Vec<SharedCalendarOccurrence>,
}

/// Disclosure policy governing how raw occurrences are projected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShareProjectionMode {
    /// Unauthenticated public calendar link.
    Public {
        /// Whether non-private event titles may be revealed.
        show_event_titles: bool,
    },
    /// Authenticated recipient with an accepted personal share.
    Personal(CalendarShareRole),
}

/// Authorized target for mutating events on an edit-shared calendar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedWriteTarget {
    /// Share identifier.
    pub share_id: Uuid,
    /// Calendar owner's user ID (used to route provider write cleanly).
    pub owner_user_id: String,
    /// Shared calendar identifier.
    pub calendar_id: Uuid,
}

/// Owned calendar metadata checked before managing sharing settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnedCalendarMeta {
    /// Calendar identifier.
    pub calendar_id: Uuid,
    /// Calendar display name.
    pub calendar_name: String,
    /// Owner's user identifier.
    pub owner_user_id: String,
}

/// Domain errors for calendar sharing operations.
#[derive(Debug, Error)]
pub enum CalendarSharingError {
    /// Calendar, share, or public link does not exist or is disabled.
    #[error("calendar share resource not found")]
    NotFound,
    /// Requester lacks permission for the operation.
    #[error("forbidden: {0}")]
    Forbidden(String),
    /// Caller supplied invalid input.
    #[error("invalid request: {0}")]
    Invalid(String),
    /// Conflicting state.
    #[error("conflict: {0}")]
    Conflict(String),
    /// Storage or unexpected failure.
    #[error("internal sharing error: {0}")]
    Internal(String),
}

/// Maximum time span allowed for a single shared or public calendar read (95 days).
pub const MAX_SHARE_WINDOW_DAYS: i64 = 95;

/// Normalize and validate a recipient email address.
pub fn normalize_recipient_email(raw: &str) -> Result<String, CalendarSharingError> {
    let trimmed = raw.trim().to_ascii_lowercase();
    let Some((local, domain)) = trimmed.split_once('@') else {
        return Err(CalendarSharingError::Invalid(
            "recipient email must include '@'".into(),
        ));
    };
    if local.is_empty()
        || domain.is_empty()
        || !domain.contains('.')
        || trimmed.contains(char::is_whitespace)
        || trimmed.len() > 320
    {
        return Err(CalendarSharingError::Invalid(
            "recipient email is not valid".into(),
        ));
    }
    Ok(trimmed)
}

/// Validate a bounded `[start, end)` query window.
pub fn validate_window(
    start: DateTime<Utc>,
    end: DateTime<Utc>,
) -> Result<(), CalendarSharingError> {
    if end <= start {
        return Err(CalendarSharingError::Invalid(
            "end must be after start".into(),
        ));
    }
    if (end - start).num_days() > MAX_SHARE_WINDOW_DAYS {
        return Err(CalendarSharingError::Invalid(format!(
            "window cannot exceed {MAX_SHARE_WINDOW_DAYS} days"
        )));
    }
    Ok(())
}

/// Generate a 64-hex-character opaque URL token.
pub fn generate_share_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

/// Project raw occurrences according to the viewer's sharing mode and privacy rules.
pub fn project_shared_occurrences(
    raw: Vec<RawSharedOccurrence>,
    mode: ShareProjectionMode,
) -> Vec<SharedCalendarOccurrence> {
    let mut projected = Vec::with_capacity(raw.len());
    for item in raw {
        if item.status == EventStatus::Cancelled {
            continue;
        }
        let is_private = matches!(
            item.visibility,
            EventVisibility::Private | EventVisibility::Confidential
        );
        let is_free = item.transparency == EventTransparency::Transparent;
        let is_non_busy_kind = matches!(
            item.event_type,
            EventType::Birthday | EventType::WorkingLocation
        );

        match mode {
            ShareProjectionMode::Public { show_event_titles } => {
                if is_free || is_non_busy_kind {
                    continue;
                }
                let reveal_title = show_event_titles && !is_private;
                projected.push(SharedCalendarOccurrence {
                    event_id: item.event_id,
                    occurrence_key: item.occurrence_key,
                    calendar_id: item.calendar_id,
                    starts_at: item.starts_at,
                    ends_at: item.ends_at,
                    start_date: item.start_date,
                    end_date: item.end_date,
                    title: reveal_title.then_some(item.title),
                    description: None,
                    location: None,
                    is_busy_only: !reveal_title,
                    can_edit: false,
                });
            }
            ShareProjectionMode::Personal(CalendarShareRole::FreeBusy) => {
                if is_free || is_non_busy_kind {
                    continue;
                }
                projected.push(SharedCalendarOccurrence {
                    event_id: item.event_id,
                    occurrence_key: item.occurrence_key,
                    calendar_id: item.calendar_id,
                    starts_at: item.starts_at,
                    ends_at: item.ends_at,
                    start_date: item.start_date,
                    end_date: item.end_date,
                    title: None,
                    description: None,
                    location: None,
                    is_busy_only: true,
                    can_edit: false,
                });
            }
            ShareProjectionMode::Personal(CalendarShareRole::View) => {
                projected.push(SharedCalendarOccurrence {
                    event_id: item.event_id,
                    occurrence_key: item.occurrence_key,
                    calendar_id: item.calendar_id,
                    starts_at: item.starts_at,
                    ends_at: item.ends_at,
                    start_date: item.start_date,
                    end_date: item.end_date,
                    title: (!is_private).then_some(item.title),
                    description: if is_private { None } else { item.description },
                    location: if is_private { None } else { item.location },
                    is_busy_only: is_private,
                    can_edit: false,
                });
            }
            ShareProjectionMode::Personal(CalendarShareRole::Edit) => {
                projected.push(SharedCalendarOccurrence {
                    event_id: item.event_id,
                    occurrence_key: item.occurrence_key,
                    calendar_id: item.calendar_id,
                    starts_at: item.starts_at,
                    ends_at: item.ends_at,
                    start_date: item.start_date,
                    end_date: item.end_date,
                    title: (!is_private).then_some(item.title),
                    description: if is_private { None } else { item.description },
                    location: if is_private { None } else { item.location },
                    is_busy_only: is_private,
                    can_edit: !is_private,
                });
            }
        }
    }
    projected
}

/// Outbound persistence port for personal calendar shares and public links.
pub trait CalendarSharingRepository: Send + Sync + 'static {
    /// Verify `owner_user_id` owns `calendar_id` and return its metadata.
    fn owned_calendar(
        &self,
        owner_user_id: &str,
        calendar_id: Uuid,
    ) -> impl Future<Output = Result<Option<OwnedCalendarMeta>, CalendarSharingError>> + Send;

    /// Return all normalized email addresses belonging to `user_id`.
    fn user_emails(
        &self,
        user_id: &str,
    ) -> impl Future<Output = Result<Vec<String>, CalendarSharingError>> + Send;

    /// Resolve a Rox user ID matching `normalized_email`, if an account exists.
    fn resolve_user_id_by_email(
        &self,
        normalized_email: &str,
    ) -> impl Future<Output = Result<Option<String>, CalendarSharingError>> + Send;

    /// Owner's personal scheduling profile ID, if any.
    fn personal_booking_profile_id(
        &self,
        owner_user_id: &str,
    ) -> impl Future<Output = Result<Option<Uuid>, CalendarSharingError>> + Send;

    /// List active (non-revoked) personal shares for `calendar_id`.
    fn list_shares_for_calendar(
        &self,
        calendar_id: Uuid,
    ) -> impl Future<Output = Result<Vec<CalendarShare>, CalendarSharingError>> + Send;

    /// Fetch a single share by ID.
    fn get_share(
        &self,
        share_id: Uuid,
    ) -> impl Future<Output = Result<Option<CalendarShare>, CalendarSharingError>> + Send;

    /// Fetch a single active (non-revoked) share by its invite token.
    fn get_share_by_token(
        &self,
        invite_token: &str,
    ) -> impl Future<Output = Result<Option<CalendarShare>, CalendarSharingError>> + Send;

    /// Create or update an active share for `(calendar_id, recipient_email)`.
    fn upsert_share(
        &self,
        calendar_id: Uuid,
        owner_user_id: &str,
        recipient_email: &str,
        recipient_user_id: Option<&str>,
        role: CalendarShareRole,
        invite_token: &str,
    ) -> impl Future<Output = Result<CalendarShare, CalendarSharingError>> + Send;

    /// Update the role of an existing active share.
    fn update_share_role(
        &self,
        share_id: Uuid,
        role: CalendarShareRole,
    ) -> impl Future<Output = Result<Option<CalendarShare>, CalendarSharingError>> + Send;

    /// Mark a share as accepted and attach `recipient_user_id`.
    fn mark_share_accepted(
        &self,
        share_id: Uuid,
        recipient_user_id: &str,
    ) -> impl Future<Output = Result<Option<CalendarShare>, CalendarSharingError>> + Send;

    /// Mark a share as revoked.
    fn mark_share_revoked(
        &self,
        share_id: Uuid,
    ) -> impl Future<Output = Result<bool, CalendarSharingError>> + Send;

    /// List pending and accepted shares addressed to `user_id` or any of `emails`.
    fn list_incoming_shares(
        &self,
        user_id: &str,
        emails: &[String],
    ) -> impl Future<Output = Result<Vec<CalendarShare>, CalendarSharingError>> + Send;

    /// Fetch the public link configuration for `calendar_id`.
    fn get_public_link_for_calendar(
        &self,
        calendar_id: Uuid,
    ) -> impl Future<Output = Result<Option<PublicCalendarLink>, CalendarSharingError>> + Send;

    /// Fetch an enabled public link by its public URL token.
    fn get_enabled_public_link_by_token(
        &self,
        token: &str,
    ) -> impl Future<Output = Result<Option<PublicCalendarLink>, CalendarSharingError>> + Send;

    /// Create or update the public link for `calendar_id`.
    fn upsert_public_link(
        &self,
        calendar_id: Uuid,
        owner_user_id: &str,
        token: &str,
        enabled: bool,
        show_event_titles: bool,
        regenerate_token: bool,
    ) -> impl Future<Output = Result<PublicCalendarLink, CalendarSharingError>> + Send;

    /// Delete the public link for `calendar_id`.
    fn delete_public_link(
        &self,
        calendar_id: Uuid,
    ) -> impl Future<Output = Result<bool, CalendarSharingError>> + Send;

    /// List raw occurrences on `calendar_id` intersecting `[start, end)`.
    fn list_raw_occurrences_for_calendar(
        &self,
        calendar_id: Uuid,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> impl Future<Output = Result<Vec<RawSharedOccurrence>, CalendarSharingError>> + Send;

    /// Check whether `event_id` exists as an active event on `calendar_id`,
    /// returning `Some(true)` if private/confidential, `Some(false)` if editable,
    /// or `None` if the event does not belong to `calendar_id`.
    fn event_privacy_on_calendar(
        &self,
        event_id: Uuid,
        calendar_id: Uuid,
    ) -> impl Future<Output = Result<Option<bool>, CalendarSharingError>> + Send;
}

/// Inbound domain service trait for calendar sharing and public links.
pub trait CalendarSharingService: Send + Sync + 'static {
    /// Load sharing settings for an owned calendar.
    fn get_settings(
        &self,
        requester_id: &str,
        calendar_id: Uuid,
    ) -> impl Future<Output = Result<CalendarShareSettings, CalendarSharingError>> + Send;

    /// Invite or update a recipient's share on an owned calendar.
    fn create_share(
        &self,
        requester_id: &str,
        calendar_id: Uuid,
        recipient_email: &str,
        role: CalendarShareRole,
    ) -> impl Future<Output = Result<CalendarShare, CalendarSharingError>> + Send;

    /// Update the permission role of an existing share.
    fn update_share_role(
        &self,
        requester_id: &str,
        share_id: Uuid,
        role: CalendarShareRole,
    ) -> impl Future<Output = Result<CalendarShare, CalendarSharingError>> + Send;

    /// Revoke a share (by owner) or remove a shared calendar (by recipient).
    fn revoke_share(
        &self,
        requester_id: &str,
        share_id: Uuid,
    ) -> impl Future<Output = Result<(), CalendarSharingError>> + Send;

    /// List pending and accepted calendars shared with `requester_id`.
    fn list_incoming_shares(
        &self,
        requester_id: &str,
    ) -> impl Future<Output = Result<Vec<CalendarShare>, CalendarSharingError>> + Send;

    /// Accept a pending share by share ID.
    fn accept_share(
        &self,
        requester_id: &str,
        share_id: Uuid,
    ) -> impl Future<Output = Result<CalendarShare, CalendarSharingError>> + Send;

    /// Accept a pending share via its invite token.
    fn accept_share_by_token(
        &self,
        requester_id: &str,
        invite_token: &str,
    ) -> impl Future<Output = Result<CalendarShare, CalendarSharingError>> + Send;

    /// Enable, update, or regenerate the public link for an owned calendar.
    fn upsert_public_link(
        &self,
        requester_id: &str,
        calendar_id: Uuid,
        enabled: bool,
        show_event_titles: bool,
        regenerate_token: bool,
    ) -> impl Future<Output = Result<PublicCalendarLink, CalendarSharingError>> + Send;

    /// Revoke and delete the public link for an owned calendar.
    fn revoke_public_link(
        &self,
        requester_id: &str,
        calendar_id: Uuid,
    ) -> impl Future<Output = Result<(), CalendarSharingError>> + Send;

    /// List occurrences on an accepted shared calendar for `requester_id`.
    fn list_shared_occurrences(
        &self,
        requester_id: &str,
        share_id: Uuid,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> impl Future<Output = Result<Vec<SharedCalendarOccurrence>, CalendarSharingError>> + Send;

    /// Authorize an authenticated recipient to create events on an `edit`-shared calendar.
    fn authorize_shared_write(
        &self,
        requester_id: &str,
        share_id: Uuid,
    ) -> impl Future<Output = Result<SharedWriteTarget, CalendarSharingError>> + Send;

    /// Authorize an authenticated recipient to update or delete a specific non-private
    /// event on an `edit`-shared calendar.
    fn authorize_shared_event_write(
        &self,
        requester_id: &str,
        share_id: Uuid,
        event_id: Uuid,
    ) -> impl Future<Output = Result<SharedWriteTarget, CalendarSharingError>> + Send;

    /// Read an unauthenticated public calendar feed by its token.
    fn get_public_calendar_feed(
        &self,
        token: &str,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> impl Future<Output = Result<PublicCalendarFeed, CalendarSharingError>> + Send;
}

/// Default domain implementation of [`CalendarSharingService`].
pub struct CalendarSharingServiceImpl<R> {
    repository: R,
}

impl<R> CalendarSharingServiceImpl<R> {
    /// Construct a new sharing service backed by `repository`.
    pub fn new(repository: R) -> Self {
        Self { repository }
    }
}

impl<R: CalendarSharingRepository> CalendarSharingServiceImpl<R> {
    async fn is_recipient(
        &self,
        requester_id: &str,
        share: &CalendarShare,
    ) -> Result<bool, CalendarSharingError> {
        if share.recipient_user_id.as_deref() == Some(requester_id) {
            return Ok(true);
        }
        let emails = self.repository.user_emails(requester_id).await?;
        Ok(emails
            .iter()
            .any(|email| email.eq_ignore_ascii_case(&share.recipient_email)))
    }
}

impl<R: CalendarSharingRepository> CalendarSharingService for CalendarSharingServiceImpl<R> {
    async fn get_settings(
        &self,
        requester_id: &str,
        calendar_id: Uuid,
    ) -> Result<CalendarShareSettings, CalendarSharingError> {
        let meta = self
            .repository
            .owned_calendar(requester_id, calendar_id)
            .await?
            .ok_or_else(|| {
                CalendarSharingError::Forbidden("only the calendar owner can manage sharing".into())
            })?;
        let shares = self
            .repository
            .list_shares_for_calendar(calendar_id)
            .await?;
        let public_link = self
            .repository
            .get_public_link_for_calendar(calendar_id)
            .await?;
        let booking_profile_id = self
            .repository
            .personal_booking_profile_id(requester_id)
            .await?;
        Ok(CalendarShareSettings {
            calendar_id: meta.calendar_id,
            calendar_name: meta.calendar_name,
            shares,
            public_link,
            booking_profile_id,
        })
    }

    async fn create_share(
        &self,
        requester_id: &str,
        calendar_id: Uuid,
        recipient_email: &str,
        role: CalendarShareRole,
    ) -> Result<CalendarShare, CalendarSharingError> {
        let normalized = normalize_recipient_email(recipient_email)?;
        let _meta = self
            .repository
            .owned_calendar(requester_id, calendar_id)
            .await?
            .ok_or_else(|| {
                CalendarSharingError::Forbidden("only the calendar owner can share it".into())
            })?;
        let own_emails = self.repository.user_emails(requester_id).await?;
        if own_emails
            .iter()
            .any(|email| email.eq_ignore_ascii_case(&normalized))
        {
            return Err(CalendarSharingError::Invalid(
                "cannot share a calendar with your own email address".into(),
            ));
        }
        let recipient_user_id = self
            .repository
            .resolve_user_id_by_email(&normalized)
            .await?;
        if recipient_user_id.as_deref() == Some(requester_id) {
            return Err(CalendarSharingError::Invalid(
                "cannot share a calendar with yourself".into(),
            ));
        }
        let invite_token = generate_share_token();
        self.repository
            .upsert_share(
                calendar_id,
                requester_id,
                &normalized,
                recipient_user_id.as_deref(),
                role,
                &invite_token,
            )
            .await
    }

    async fn update_share_role(
        &self,
        requester_id: &str,
        share_id: Uuid,
        role: CalendarShareRole,
    ) -> Result<CalendarShare, CalendarSharingError> {
        let existing = self
            .repository
            .get_share(share_id)
            .await?
            .ok_or(CalendarSharingError::NotFound)?;
        if existing.status == CalendarShareStatus::Revoked {
            return Err(CalendarSharingError::NotFound);
        }
        if existing.owner_user_id != requester_id {
            return Err(CalendarSharingError::Forbidden(
                "only the calendar owner can change share permissions".into(),
            ));
        }
        self.repository
            .update_share_role(share_id, role)
            .await?
            .ok_or(CalendarSharingError::NotFound)
    }

    async fn revoke_share(
        &self,
        requester_id: &str,
        share_id: Uuid,
    ) -> Result<(), CalendarSharingError> {
        let existing = self
            .repository
            .get_share(share_id)
            .await?
            .ok_or(CalendarSharingError::NotFound)?;
        let allowed = existing.owner_user_id == requester_id
            || self.is_recipient(requester_id, &existing).await?;
        if !allowed {
            return Err(CalendarSharingError::Forbidden(
                "only the owner or recipient can revoke this share".into(),
            ));
        }
        self.repository.mark_share_revoked(share_id).await?;
        Ok(())
    }

    async fn list_incoming_shares(
        &self,
        requester_id: &str,
    ) -> Result<Vec<CalendarShare>, CalendarSharingError> {
        let emails = self.repository.user_emails(requester_id).await?;
        self.repository
            .list_incoming_shares(requester_id, &emails)
            .await
    }

    async fn accept_share(
        &self,
        requester_id: &str,
        share_id: Uuid,
    ) -> Result<CalendarShare, CalendarSharingError> {
        let existing = self
            .repository
            .get_share(share_id)
            .await?
            .ok_or(CalendarSharingError::NotFound)?;
        if existing.status == CalendarShareStatus::Revoked {
            return Err(CalendarSharingError::NotFound);
        }
        if !self.is_recipient(requester_id, &existing).await? {
            return Err(CalendarSharingError::Forbidden(
                "this calendar invite belongs to another recipient".into(),
            ));
        }
        self.repository
            .mark_share_accepted(share_id, requester_id)
            .await?
            .ok_or(CalendarSharingError::NotFound)
    }

    async fn accept_share_by_token(
        &self,
        requester_id: &str,
        invite_token: &str,
    ) -> Result<CalendarShare, CalendarSharingError> {
        let trimmed = invite_token.trim();
        if trimmed.is_empty() {
            return Err(CalendarSharingError::NotFound);
        }
        let existing = self
            .repository
            .get_share_by_token(trimmed)
            .await?
            .ok_or(CalendarSharingError::NotFound)?;
        if existing.status == CalendarShareStatus::Revoked {
            return Err(CalendarSharingError::NotFound);
        }
        if !self.is_recipient(requester_id, &existing).await? {
            return Err(CalendarSharingError::Forbidden(
                "this calendar invite was issued for a different email address".into(),
            ));
        }
        self.repository
            .mark_share_accepted(existing.id, requester_id)
            .await?
            .ok_or(CalendarSharingError::NotFound)
    }

    async fn upsert_public_link(
        &self,
        requester_id: &str,
        calendar_id: Uuid,
        enabled: bool,
        show_event_titles: bool,
        regenerate_token: bool,
    ) -> Result<PublicCalendarLink, CalendarSharingError> {
        let _meta = self
            .repository
            .owned_calendar(requester_id, calendar_id)
            .await?
            .ok_or_else(|| {
                CalendarSharingError::Forbidden(
                    "only the calendar owner can manage the public link".into(),
                )
            })?;
        let token = generate_share_token();
        self.repository
            .upsert_public_link(
                calendar_id,
                requester_id,
                &token,
                enabled,
                show_event_titles,
                regenerate_token,
            )
            .await
    }

    async fn revoke_public_link(
        &self,
        requester_id: &str,
        calendar_id: Uuid,
    ) -> Result<(), CalendarSharingError> {
        let _meta = self
            .repository
            .owned_calendar(requester_id, calendar_id)
            .await?
            .ok_or_else(|| {
                CalendarSharingError::Forbidden(
                    "only the calendar owner can revoke the public link".into(),
                )
            })?;
        self.repository.delete_public_link(calendar_id).await?;
        Ok(())
    }

    async fn list_shared_occurrences(
        &self,
        requester_id: &str,
        share_id: Uuid,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<Vec<SharedCalendarOccurrence>, CalendarSharingError> {
        validate_window(start, end)?;
        let share = self
            .repository
            .get_share(share_id)
            .await?
            .ok_or(CalendarSharingError::NotFound)?;
        if share.status != CalendarShareStatus::Accepted {
            return Err(CalendarSharingError::Forbidden(
                "accept the calendar invite before viewing its events".into(),
            ));
        }
        if !self.is_recipient(requester_id, &share).await? {
            return Err(CalendarSharingError::Forbidden(
                "not authorized to view this shared calendar".into(),
            ));
        }
        let raw = self
            .repository
            .list_raw_occurrences_for_calendar(share.calendar_id, start, end)
            .await?;
        Ok(project_shared_occurrences(
            raw,
            ShareProjectionMode::Personal(share.role),
        ))
    }

    async fn authorize_shared_write(
        &self,
        requester_id: &str,
        share_id: Uuid,
    ) -> Result<SharedWriteTarget, CalendarSharingError> {
        let share = self
            .repository
            .get_share(share_id)
            .await?
            .ok_or(CalendarSharingError::NotFound)?;
        if share.status != CalendarShareStatus::Accepted {
            return Err(CalendarSharingError::Forbidden(
                "accept the calendar invite before editing events".into(),
            ));
        }
        if !self.is_recipient(requester_id, &share).await? {
            return Err(CalendarSharingError::Forbidden(
                "not authorized to edit this shared calendar".into(),
            ));
        }
        if share.role != CalendarShareRole::Edit {
            return Err(CalendarSharingError::Forbidden(
                "this shared calendar is read-only".into(),
            ));
        }
        Ok(SharedWriteTarget {
            share_id: share.id,
            owner_user_id: share.owner_user_id,
            calendar_id: share.calendar_id,
        })
    }

    async fn authorize_shared_event_write(
        &self,
        requester_id: &str,
        share_id: Uuid,
        event_id: Uuid,
    ) -> Result<SharedWriteTarget, CalendarSharingError> {
        let target = self.authorize_shared_write(requester_id, share_id).await?;
        match self
            .repository
            .event_privacy_on_calendar(event_id, target.calendar_id)
            .await?
        {
            None => Err(CalendarSharingError::NotFound),
            Some(true) => Err(CalendarSharingError::Forbidden(
                "private events on a shared calendar cannot be modified".into(),
            )),
            Some(false) => Ok(target),
        }
    }

    async fn get_public_calendar_feed(
        &self,
        token: &str,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<PublicCalendarFeed, CalendarSharingError> {
        validate_window(start, end)?;
        let trimmed = token.trim();
        if trimmed.is_empty() {
            return Err(CalendarSharingError::NotFound);
        }
        let link = self
            .repository
            .get_enabled_public_link_by_token(trimmed)
            .await?
            .ok_or(CalendarSharingError::NotFound)?;
        let raw = self
            .repository
            .list_raw_occurrences_for_calendar(link.calendar_id, start, end)
            .await?;
        let occurrences = project_shared_occurrences(
            raw,
            ShareProjectionMode::Public {
                show_event_titles: link.show_event_titles,
            },
        );
        Ok(PublicCalendarFeed {
            calendar_name: link.calendar_name,
            calendar_color: link.calendar_color,
            calendar_time_zone: link.calendar_time_zone,
            show_event_titles: link.show_event_titles,
            booking_profile_id: link.booking_profile_id,
            occurrences,
        })
    }
}

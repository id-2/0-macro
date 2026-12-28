//! Local PostgreSQL-backed `CalendarMutationProvider` for built-in Rox calendars.

#[cfg(test)]
mod test;

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    future::Future,
    pin::Pin,
    sync::Arc,
};

use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Tz;
use rrule::RRuleSet;
use sqlx::PgPool;
use uuid::Uuid;

use calendar_events_core::{
    ics::{
        CalendarEventExport, CalendarEventExportAccess, IcsParticipant, IcsPurpose,
        render_event_ics,
    },
    models::{
        ActorInboxes, AttendeeResponseStatus, CalendarAttendee, CalendarAttendeeInput,
        CalendarEvent, CalendarEventDraft, CalendarEventOverride, CalendarEventPatch,
        CalendarEventSource, CalendarEventUpsert, CalendarOccurrence, ConferenceChange, EventStart,
        EventStatus, EventTime, EventTransparency, EventType, EventVisibility, GuestPolicy,
        OccurrenceRange, ProviderCalendarTarget, ProviderEventSource, ViewerCapabilities,
    },
    ports::{
        CalendarMutationProvider, CalendarProviderError, CalendarProviderErrorKind,
        CalendarRsvpScope, CalendarUpdateScope, ProviderImportOutcome,
        ProviderInstanceUpdateOutcome, ProviderInviteOutcome, ProviderRsvpOutcome,
        ProviderSeriesMutationOutcome,
    },
};

use crate::pg::StoredSourceProjection;

const COMPACT_DATE: &str = "%Y%m%d";
const COMPACT_DATE_TIME: &str = "%Y%m%dT%H%M%S";
const COMPACT_INSTANT: &str = "%Y%m%dT%H%M%SZ";
/// Maximum expanded occurrences within a materialization horizon.
const MAX_OCCURRENCES: u16 = 2500;

/// Best-effort outbound sender for `.ics` invitations from `@rox.one` organizers.
pub trait RoxInviteEmailSender: Send + Sync + 'static {
    /// Deliver an iCalendar invitation to newly invited or updated recipients.
    fn send_invite(
        &self,
        organizer_email: String,
        organizer_name: Option<String>,
        recipients: Vec<String>,
        subject: String,
        ics_content: String,
    ) -> Pin<Box<dyn Future<Output = ()> + Send>>;
}

/// Built-in Rox calendar mutation provider backed by PostgreSQL projections and
/// RFC 5545 recurrence expansion (`rrule`).
#[derive(Clone)]
pub struct RoxCalendarProvider {
    pool: PgPool,
    invite_sender: Option<Arc<dyn RoxInviteEmailSender>>,
}

impl RoxCalendarProvider {
    /// Construct a provider using the shared RoxDB connection pool.
    pub fn new(pool: PgPool) -> Self {
        Self {
            pool,
            invite_sender: None,
        }
    }

    /// Configure an optional `.ics` email invite sender for external attendees.
    pub fn with_invite_sender(mut self, sender: Arc<dyn RoxInviteEmailSender>) -> Self {
        self.invite_sender = Some(sender);
        self
    }

    async fn load_organizer_identity(
        &self,
        email_link_id: Uuid,
        owner_id: &str,
    ) -> Result<(String, Option<String>), CalendarProviderError> {
        let row = sqlx::query!(
            r#"
            SELECT
                l.email_address,
                NULLIF(trim(COALESCE(NULLIF(trim(u.name), ''), mu.username)), '') AS display_name
            FROM email_links l
            LEFT JOIN "User" u ON u.id = $2
            LEFT JOIN rox_user mu ON mu.id = u.rox_user_id
            WHERE l.id = $1
            LIMIT 1
            "#,
            email_link_id,
            owner_id,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(|err| {
            CalendarProviderError::new(
                CalendarProviderErrorKind::Transient,
                format!("failed to load organizer identity: {err}"),
            )
        })?;
        let Some(row) = row else {
            return Err(CalendarProviderError::new(
                CalendarProviderErrorKind::Permanent,
                "Rox calendar email link does not exist",
            ));
        };
        Ok((row.email_address, row.display_name))
    }

    async fn load_projection(
        &self,
        target: &ProviderCalendarTarget,
        provider_event_id: &str,
    ) -> Result<Option<(StoredSourceProjection, ProviderEventSource)>, CalendarProviderError> {
        let row = sqlx::query!(
            r#"
            SELECT
                normalized_payload,
                provider_access_role,
                provider_recurring_event_id,
                provider_etag
            FROM calendar_event_sources
            WHERE account_id = $1
              AND calendar_id = $2
              AND provider_event_id = $3
              AND source_kind = 'rox'
            LIMIT 1
            "#,
            target.account_id,
            target.calendar_id,
            provider_event_id,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(|err| {
            CalendarProviderError::new(
                CalendarProviderErrorKind::Transient,
                format!("failed to load Rox calendar event source: {err}"),
            )
        })?;
        let Some(row) = row else {
            return Ok(None);
        };
        let projection: StoredSourceProjection = serde_json::from_value(row.normalized_payload)
            .map_err(|err| {
                CalendarProviderError::new(
                    CalendarProviderErrorKind::Permanent,
                    format!("malformed stored Rox event projection: {err}"),
                )
            })?;
        let source = ProviderEventSource {
            automatic_decline: projection.automatic_decline.clone(),
            binding: target.binding,
            email_link_id: target.email_link_id,
            account_id: target.account_id,
            calendar_id: target.calendar_id,
            observed_access_role: row
                .provider_access_role
                .or_else(|| target.observed_access_role.clone()),
            provider_event_id: provider_event_id.to_string(),
            provider_recurring_event_id: row.provider_recurring_event_id,
            provider_etag: row.provider_etag,
            raw_payload: serde_json::json!({}),
        };
        Ok(Some((projection, source)))
    }

    async fn notify_external_invitees(&self, event: &CalendarEvent, recipients: Vec<String>) {
        let Some(sender) = &self.invite_sender else {
            return;
        };
        let Some(organizer_email) = event.organizer_email.clone() else {
            return;
        };
        let recipients: Vec<String> = recipients
            .into_iter()
            .filter(|email| !email.eq_ignore_ascii_case(&organizer_email))
            .collect();
        if recipients.is_empty() {
            return;
        }
        let participants: Vec<IcsParticipant> = event
            .attendees
            .iter()
            .map(|attendee| IcsParticipant {
                email: attendee.email.clone(),
                name: attendee.display_name.clone(),
            })
            .collect();
        let export = CalendarEventExport {
            access: CalendarEventExportAccess::OwnCopy,
            owner_id: event.owner_id.clone(),
            event_type: event.event_type,
            ical_uid: event.ical_uid.clone(),
            sequence: event.sequence,
            title: event.title.clone(),
            description: event.description.clone(),
            location: event.location.clone(),
            time: event.time.clone(),
            recurrence_lines: event.recurrence_lines.clone(),
            organizer_email: event.organizer_email.clone(),
            organizer_name: event.organizer_name.clone(),
            updated_at: event.updated_at,
        };
        let ics = render_event_ics(
            &export,
            IcsPurpose::Forward {
                join_link: None,
                invitees: Some(&participants),
            },
        );
        sender
            .send_invite(
                organizer_email,
                event.organizer_name.clone(),
                recipients,
                event.title.clone(),
                ics,
            )
            .await;
    }
}

impl CalendarMutationProvider for RoxCalendarProvider {
    async fn delete_created_event(
        &self,
        _access_token: &str,
        target: &ProviderCalendarTarget,
        creation_key: Uuid,
    ) -> Result<Vec<String>, CalendarProviderError> {
        let uuid = Uuid::new_v5(&creation_key, target.owner_id.as_bytes());
        Ok(vec![format!("rox-evt:{uuid}")])
    }

    async fn create_event(
        &self,
        _access_token: &str,
        target: &ProviderCalendarTarget,
        draft: &CalendarEventDraft,
    ) -> Result<CalendarEventUpsert, CalendarProviderError> {
        if draft.out_of_office.is_some() {
            return Err(CalendarProviderError::refused(
                "Rox calendars do not support out-of-office auto-decline events",
            ));
        }
        validate_rox_conference(draft.conference)?;

        let (organizer_email, organizer_name) = self
            .load_organizer_identity(target.email_link_id, &target.owner_id)
            .await?;

        let event_uuid = draft
            .idempotency_key
            .map(|key| Uuid::new_v5(&key, target.owner_id.as_bytes()))
            .unwrap_or_else(Uuid::now_v7);
        let provider_event_id = format!("rox-evt:{event_uuid}");
        let ical_uid = format!("{event_uuid}@rox.one");
        let now = Utc::now();
        let event_id = Uuid::now_v7();

        let attendees = build_attendees(
            &draft.attendees,
            &organizer_email,
            organizer_name.as_deref(),
            &[],
        );

        let event = CalendarEvent {
            color_id: None,
            id: event_id,
            owner_id: target.owner_id.clone(),
            ical_uid,
            calendar_id: Some(target.calendar_id),
            sources: Vec::new(),
            title: draft.title.clone(),
            description: draft.description.clone().filter(|s| !s.is_empty()),
            location: draft.location.clone().filter(|s| !s.is_empty()),
            status: EventStatus::Confirmed,
            visibility: draft.visibility.unwrap_or_default(),
            transparency: draft.transparency.unwrap_or_default(),
            event_type: EventType::Default,
            time: draft.time.clone(),
            recurrence_lines: draft.recurrence_lines.clone(),
            organizer_email: Some(organizer_email.clone()),
            organizer_name: organizer_name.clone(),
            creator_email: Some(organizer_email),
            creator_name: organizer_name,
            conference_url: None,
            conference_provider: None,
            sequence: 0,
            is_read_only: target.is_read_only,
            attendees,
            reminders: draft.reminders.clone().unwrap_or_default(),
            guest_policy: GuestPolicy::default(),
            is_snapshot: false,
            viewer_can: ViewerCapabilities::NONE,
            created_at: now,
            updated_at: now,
        };

        let occurrences = materialize_occurrences(
            event.id,
            &event.time,
            &event.recurrence_lines,
            &[],
            &target.range,
        )?;
        let recipients: Vec<String> = event.attendees.iter().map(|a| a.email.clone()).collect();
        self.notify_external_invitees(&event, recipients).await;

        Ok(CalendarEventUpsert {
            event,
            source: CalendarEventSource::Rox(ProviderEventSource {
                automatic_decline: None,
                binding: target.binding,
                email_link_id: target.email_link_id,
                account_id: target.account_id,
                calendar_id: target.calendar_id,
                observed_access_role: target
                    .observed_access_role
                    .clone()
                    .or_else(|| Some("owner".to_string())),
                provider_event_id,
                provider_recurring_event_id: None,
                provider_etag: None,
                raw_payload: serde_json::json!({}),
            }),
            overrides: Vec::new(),
            occurrences,
        })
    }

    async fn update_event(
        &self,
        _access_token: &str,
        target: &ProviderCalendarTarget,
        provider_event_id: &str,
        patch: &CalendarEventPatch,
    ) -> Result<Option<CalendarEventUpsert>, CalendarProviderError> {
        if patch.out_of_office.is_some() {
            return Err(CalendarProviderError::refused(
                "Rox calendars do not support out-of-office auto-decline events",
            ));
        }
        validate_rox_conference(patch.conference)?;

        let Some((mut projection, source)) =
            self.load_projection(target, provider_event_id).await?
        else {
            return Ok(None);
        };

        let previous_attendees = projection.event.attendees.clone();
        apply_patch_to_event(&mut projection.event, patch);
        if let Some(lines) = &patch.recurrence_lines {
            projection.event.recurrence_lines = lines.clone();
            if lines.is_empty() {
                projection.overrides.clear();
            }
        }
        if patch.time.is_some() || patch.recurrence_lines.is_some() {
            prune_stale_overrides(
                &projection.event.time,
                &projection.event.recurrence_lines,
                &mut projection.overrides,
                &target.range,
            )?;
        }

        projection.event.sequence = projection.event.sequence.saturating_add(1);
        projection.event.updated_at = Utc::now();

        let occurrences = materialize_occurrences(
            projection.event.id,
            &projection.event.time,
            &projection.event.recurrence_lines,
            &projection.overrides,
            &target.range,
        )?;

        if patch.attendees.is_some()
            || patch.time.is_some()
            || patch.title.is_some()
            || patch.location.is_some()
            || patch.description.is_some()
        {
            let recipients =
                updated_invite_recipients(&previous_attendees, &projection.event.attendees, patch);
            self.notify_external_invitees(&projection.event, recipients)
                .await;
        }

        Ok(Some(CalendarEventUpsert {
            event: projection.event,
            source: CalendarEventSource::Rox(source),
            overrides: projection.overrides,
            occurrences,
        }))
    }

    async fn update_event_instance(
        &self,
        _access_token: &str,
        target: &ProviderCalendarTarget,
        master_provider_event_id: &str,
        original_start: &str,
        patch: &CalendarEventPatch,
    ) -> Result<ProviderInstanceUpdateOutcome, CalendarProviderError> {
        if patch.out_of_office.is_some() {
            return Err(CalendarProviderError::refused(
                "Rox calendars do not support out-of-office auto-decline events",
            ));
        }
        validate_rox_conference(patch.conference)?;

        let Some(start) = parse_occurrence_start(original_start) else {
            return Err(CalendarProviderError::new(
                CalendarProviderErrorKind::Permanent,
                "the occurrence identifier is not a recognizable start",
            ));
        };
        let Some((mut projection, source)) = self
            .load_projection(target, master_provider_event_id)
            .await?
        else {
            return Ok(ProviderInstanceUpdateOutcome::SeriesGone);
        };

        let key = start.occurrence_key();
        let existing_idx = projection
            .overrides
            .iter()
            .position(|ov| ov.recurrence_id == key);
        let cancelled = existing_idx
            .is_some_and(|idx| projection.overrides[idx].status == Some(EventStatus::Cancelled));
        let exists_in_rule = occurrence_exists_in_series(
            &projection.event.time,
            &projection.event.recurrence_lines,
            &projection.overrides,
            &start,
        )?;

        if cancelled || !exists_in_rule {
            let occurrences = materialize_occurrences(
                projection.event.id,
                &projection.event.time,
                &projection.event.recurrence_lines,
                &projection.overrides,
                &target.range,
            )?;
            return Ok(ProviderInstanceUpdateOutcome::OccurrenceGone(Box::new(
                CalendarEventUpsert {
                    event: projection.event,
                    source: CalendarEventSource::Rox(source),
                    overrides: projection.overrides,
                    occurrences,
                },
            )));
        }

        let now = Utc::now();
        let organizer_email = projection
            .event
            .organizer_email
            .as_deref()
            .unwrap_or_default()
            .to_string();
        let base_time = instance_time_from_master(&projection.event.time, &start);
        let override_entry = if let Some(idx) = existing_idx {
            &mut projection.overrides[idx]
        } else {
            projection.overrides.push(CalendarEventOverride {
                color_id: None,
                reminders: None,
                automatic_decline: None,
                sequence: Some(0),
                source_updated_at: Some(now),
                recurrence_id: key.clone(),
                original_time: start.clone(),
                time: base_time,
                title: None,
                description: None,
                location: None,
                status: Some(EventStatus::Confirmed),
                visibility: None,
                transparency: None,
                attendees: None,
            });
            projection
                .overrides
                .last_mut()
                .expect("override just pushed")
        };

        apply_patch_to_override(
            override_entry,
            patch,
            &organizer_email,
            &projection.event.attendees,
            now,
        );
        projection.event.sequence = projection.event.sequence.saturating_add(1);
        projection.event.updated_at = now;

        let occurrences = materialize_occurrences(
            projection.event.id,
            &projection.event.time,
            &projection.event.recurrence_lines,
            &projection.overrides,
            &target.range,
        )?;

        Ok(ProviderInstanceUpdateOutcome::Applied(Box::new(
            CalendarEventUpsert {
                event: projection.event,
                source: CalendarEventSource::Rox(source),
                overrides: projection.overrides,
                occurrences,
            },
        )))
    }

    async fn refresh_event(
        &self,
        _access_token: &str,
        target: &ProviderCalendarTarget,
        master_provider_event_id: &str,
    ) -> Result<Option<CalendarEventUpsert>, CalendarProviderError> {
        let Some((projection, source)) = self
            .load_projection(target, master_provider_event_id)
            .await?
        else {
            return Ok(None);
        };
        if projection.event.status == EventStatus::Cancelled {
            return Ok(None);
        }
        let occurrences = materialize_occurrences(
            projection.event.id,
            &projection.event.time,
            &projection.event.recurrence_lines,
            &projection.overrides,
            &target.range,
        )?;
        Ok(Some(CalendarEventUpsert {
            event: projection.event,
            source: CalendarEventSource::Rox(source),
            overrides: projection.overrides,
            occurrences,
        }))
    }

    async fn delete_event(
        &self,
        _access_token: &str,
        _target: &ProviderCalendarTarget,
        _provider_event_id: &str,
    ) -> Result<(), CalendarProviderError> {
        Ok(())
    }

    async fn delete_event_instance(
        &self,
        _access_token: &str,
        target: &ProviderCalendarTarget,
        master_provider_event_id: &str,
        original_start: &str,
    ) -> Result<ProviderSeriesMutationOutcome, CalendarProviderError> {
        let Some(start) = parse_occurrence_start(original_start) else {
            return Err(CalendarProviderError::new(
                CalendarProviderErrorKind::Permanent,
                "the occurrence identifier is not a recognizable start",
            ));
        };
        let Some((mut projection, source)) = self
            .load_projection(target, master_provider_event_id)
            .await?
        else {
            return Ok(ProviderSeriesMutationOutcome::Gone);
        };

        let key = start.occurrence_key();
        let now = Utc::now();
        if let Some(existing) = projection
            .overrides
            .iter_mut()
            .find(|ov| ov.recurrence_id == key)
        {
            existing.status = Some(EventStatus::Cancelled);
            existing.sequence = Some(existing.sequence.unwrap_or(0).saturating_add(1));
            existing.source_updated_at = Some(now);
        } else if occurrence_exists_in_series(
            &projection.event.time,
            &projection.event.recurrence_lines,
            &projection.overrides,
            &start,
        )? {
            projection.overrides.push(CalendarEventOverride {
                color_id: None,
                reminders: None,
                automatic_decline: None,
                sequence: Some(1),
                source_updated_at: Some(now),
                recurrence_id: key,
                original_time: start.clone(),
                time: instance_time_from_master(&projection.event.time, &start),
                title: None,
                description: None,
                location: None,
                status: Some(EventStatus::Cancelled),
                visibility: None,
                transparency: None,
                attendees: None,
            });
        } else {
            let occurrences = materialize_occurrences(
                projection.event.id,
                &projection.event.time,
                &projection.event.recurrence_lines,
                &projection.overrides,
                &target.range,
            )?;
            return Ok(ProviderSeriesMutationOutcome::Applied(Box::new(
                CalendarEventUpsert {
                    event: projection.event,
                    source: CalendarEventSource::Rox(source),
                    overrides: projection.overrides,
                    occurrences,
                },
            )));
        }

        projection.event.sequence = projection.event.sequence.saturating_add(1);
        projection.event.updated_at = now;
        let occurrences = materialize_occurrences(
            projection.event.id,
            &projection.event.time,
            &projection.event.recurrence_lines,
            &projection.overrides,
            &target.range,
        )?;
        if occurrences.is_empty() && projection.event.recurrence_lines.is_empty() {
            return Ok(ProviderSeriesMutationOutcome::SeriesDeleted);
        }
        Ok(ProviderSeriesMutationOutcome::Applied(Box::new(
            CalendarEventUpsert {
                event: projection.event,
                source: CalendarEventSource::Rox(source),
                overrides: projection.overrides,
                occurrences,
            },
        )))
    }

    async fn truncate_recurring_event(
        &self,
        _access_token: &str,
        target: &ProviderCalendarTarget,
        master_provider_event_id: &str,
        original_start: &str,
    ) -> Result<ProviderSeriesMutationOutcome, CalendarProviderError> {
        let Some(cutoff) = parse_occurrence_start(original_start) else {
            return Err(CalendarProviderError::new(
                CalendarProviderErrorKind::Permanent,
                "the occurrence identifier is not a recognizable start",
            ));
        };
        let Some((mut projection, source)) = self
            .load_projection(target, master_provider_event_id)
            .await?
        else {
            return Ok(ProviderSeriesMutationOutcome::Gone);
        };

        let master_start = event_start_of(&projection.event.time);
        if !occurrence_is_after(&cutoff, &master_start) {
            return Ok(ProviderSeriesMutationOutcome::SeriesDeleted);
        }

        projection.event.recurrence_lines =
            truncate_recurrence_lines(&projection.event.recurrence_lines, &cutoff);
        projection
            .overrides
            .retain(|ov| occurrence_is_after(&cutoff, &ov.original_time));
        projection.event.sequence = projection.event.sequence.saturating_add(1);
        projection.event.updated_at = Utc::now();

        let occurrences = materialize_occurrences(
            projection.event.id,
            &projection.event.time,
            &projection.event.recurrence_lines,
            &projection.overrides,
            &target.range,
        )?;
        if occurrences.is_empty() {
            return Ok(ProviderSeriesMutationOutcome::SeriesDeleted);
        }
        Ok(ProviderSeriesMutationOutcome::Applied(Box::new(
            CalendarEventUpsert {
                event: projection.event,
                source: CalendarEventSource::Rox(source),
                overrides: projection.overrides,
                occurrences,
            },
        )))
    }

    async fn rsvp_event(
        &self,
        _access_token: &str,
        target: &ProviderCalendarTarget,
        master_provider_event_id: &str,
        stand_in_provider_event_id: Option<&str>,
        actor: &ActorInboxes,
        response: AttendeeResponseStatus,
        scope: &CalendarRsvpScope,
    ) -> Result<ProviderRsvpOutcome, CalendarProviderError> {
        let event_key = stand_in_provider_event_id.unwrap_or(master_provider_event_id);
        let Some((mut projection, source)) = self.load_projection(target, event_key).await? else {
            return Ok(ProviderRsvpOutcome::Gone);
        };
        if projection.event.status == EventStatus::Cancelled {
            return Ok(ProviderRsvpOutcome::Gone);
        }
        let now = Utc::now();

        match scope {
            CalendarRsvpScope::All => {
                let Some(attendee) = projection
                    .event
                    .attendees
                    .iter_mut()
                    .find(|attendee| actor.matches(&attendee.email))
                else {
                    return Ok(ProviderRsvpOutcome::NotAttendee);
                };
                attendee.response_status = response;
            }
            CalendarRsvpScope::ThisEvent { recurrence_id } => {
                let Some(start) = parse_occurrence_start(recurrence_id) else {
                    return Err(CalendarProviderError::new(
                        CalendarProviderErrorKind::Permanent,
                        "the occurrence identifier is not a recognizable start",
                    ));
                };
                let key = start.occurrence_key();
                let exists = occurrence_exists_in_series(
                    &projection.event.time,
                    &projection.event.recurrence_lines,
                    &projection.overrides,
                    &start,
                )?;
                if !exists {
                    return Ok(ProviderRsvpOutcome::Gone);
                }
                let base_attendees = projection.event.attendees.clone();
                let base_time = instance_time_from_master(&projection.event.time, &start);
                let ov = if let Some(existing) = projection
                    .overrides
                    .iter_mut()
                    .find(|ov| ov.recurrence_id == key)
                {
                    existing
                } else {
                    projection.overrides.push(CalendarEventOverride {
                        color_id: None,
                        reminders: None,
                        automatic_decline: None,
                        sequence: Some(0),
                        source_updated_at: Some(now),
                        recurrence_id: key,
                        original_time: start,
                        time: base_time,
                        title: None,
                        description: None,
                        location: None,
                        status: Some(EventStatus::Confirmed),
                        visibility: None,
                        transparency: None,
                        attendees: None,
                    });
                    projection
                        .overrides
                        .last_mut()
                        .expect("override just pushed")
                };
                if ov.status == Some(EventStatus::Cancelled) {
                    return Ok(ProviderRsvpOutcome::Gone);
                }
                let list = ov.attendees.get_or_insert(base_attendees);
                let Some(attendee) = list
                    .iter_mut()
                    .find(|attendee| actor.matches(&attendee.email))
                else {
                    return Ok(ProviderRsvpOutcome::NotAttendee);
                };
                attendee.response_status = response;
                ov.sequence = Some(ov.sequence.unwrap_or(0).saturating_add(1));
                ov.source_updated_at = Some(now);
            }
        }

        projection.event.sequence = projection.event.sequence.saturating_add(1);
        projection.event.updated_at = now;
        let occurrences = materialize_occurrences(
            projection.event.id,
            &projection.event.time,
            &projection.event.recurrence_lines,
            &projection.overrides,
            &target.range,
        )?;

        Ok(ProviderRsvpOutcome::Applied(Box::new(
            CalendarEventUpsert {
                event: projection.event,
                source: CalendarEventSource::Rox(source),
                overrides: projection.overrides,
                occurrences,
            },
        )))
    }

    async fn add_attendees(
        &self,
        _access_token: &str,
        target: &ProviderCalendarTarget,
        master_provider_event_id: &str,
        actor: &ActorInboxes,
        guests: &[CalendarAttendeeInput],
        scope: &CalendarUpdateScope,
    ) -> Result<ProviderInviteOutcome, CalendarProviderError> {
        let Some((mut projection, source)) = self
            .load_projection(target, master_provider_event_id)
            .await?
        else {
            return Ok(ProviderInviteOutcome::Gone);
        };
        if projection.event.status == EventStatus::Cancelled {
            return Ok(ProviderInviteOutcome::Gone);
        }

        let is_organizer = projection
            .event
            .organizer_email
            .as_deref()
            .is_some_and(|email| actor.matches(email));
        let is_attendee = projection
            .event
            .attendees
            .iter()
            .any(|attendee| actor.matches(&attendee.email));
        if !is_organizer && !is_attendee {
            return Ok(ProviderInviteOutcome::NotAttendee);
        }
        if !is_organizer {
            return Ok(ProviderInviteOutcome::Forbidden(GuestPolicy::default()));
        }

        let now = Utc::now();
        let mut newly_added = Vec::new();
        match scope {
            CalendarUpdateScope::All => {
                for guest in guests {
                    let normalized = guest.email.trim();
                    if normalized.is_empty()
                        || projection
                            .event
                            .attendees
                            .iter()
                            .any(|existing| existing.email.eq_ignore_ascii_case(normalized))
                    {
                        continue;
                    }
                    newly_added.push(normalized.to_string());
                    projection.event.attendees.push(CalendarAttendee {
                        email: normalized.to_string(),
                        display_name: None,
                        response_status: guest
                            .response_status
                            .unwrap_or(AttendeeResponseStatus::NeedsAction),
                        is_organizer: projection
                            .event
                            .organizer_email
                            .as_deref()
                            .is_some_and(|org| org.eq_ignore_ascii_case(normalized)),
                        is_optional: guest.is_optional,
                        is_self: false,
                        comment: None,
                    });
                }
            }
            CalendarUpdateScope::ThisEvent { recurrence_id } => {
                let Some(start) = parse_occurrence_start(recurrence_id) else {
                    return Err(CalendarProviderError::new(
                        CalendarProviderErrorKind::Permanent,
                        "the occurrence identifier is not a recognizable start",
                    ));
                };
                let key = start.occurrence_key();
                let exists = occurrence_exists_in_series(
                    &projection.event.time,
                    &projection.event.recurrence_lines,
                    &projection.overrides,
                    &start,
                )?;
                let cancelled = projection
                    .overrides
                    .iter()
                    .any(|ov| ov.recurrence_id == key && ov.status == Some(EventStatus::Cancelled));
                if cancelled || !exists {
                    let occurrences = materialize_occurrences(
                        projection.event.id,
                        &projection.event.time,
                        &projection.event.recurrence_lines,
                        &projection.overrides,
                        &target.range,
                    )?;
                    return Ok(ProviderInviteOutcome::OccurrenceGone(Box::new(
                        CalendarEventUpsert {
                            event: projection.event,
                            source: CalendarEventSource::Rox(source),
                            overrides: projection.overrides,
                            occurrences,
                        },
                    )));
                }
                let organizer_email = projection.event.organizer_email.clone();
                let base_attendees = projection.event.attendees.clone();
                let base_time = instance_time_from_master(&projection.event.time, &start);
                let ov = if let Some(existing) = projection
                    .overrides
                    .iter_mut()
                    .find(|ov| ov.recurrence_id == key)
                {
                    existing
                } else {
                    projection.overrides.push(CalendarEventOverride {
                        color_id: None,
                        reminders: None,
                        automatic_decline: None,
                        sequence: Some(0),
                        source_updated_at: Some(now),
                        recurrence_id: key,
                        original_time: start,
                        time: base_time,
                        title: None,
                        description: None,
                        location: None,
                        status: Some(EventStatus::Confirmed),
                        visibility: None,
                        transparency: None,
                        attendees: None,
                    });
                    projection
                        .overrides
                        .last_mut()
                        .expect("override just pushed")
                };
                let list = ov.attendees.get_or_insert(base_attendees);
                for guest in guests {
                    let normalized = guest.email.trim();
                    if normalized.is_empty()
                        || list
                            .iter()
                            .any(|existing| existing.email.eq_ignore_ascii_case(normalized))
                    {
                        continue;
                    }
                    newly_added.push(normalized.to_string());
                    list.push(CalendarAttendee {
                        email: normalized.to_string(),
                        display_name: None,
                        response_status: guest
                            .response_status
                            .unwrap_or(AttendeeResponseStatus::NeedsAction),
                        is_organizer: organizer_email
                            .as_deref()
                            .is_some_and(|org| org.eq_ignore_ascii_case(normalized)),
                        is_optional: guest.is_optional,
                        is_self: false,
                        comment: None,
                    });
                }
                ov.sequence = Some(ov.sequence.unwrap_or(0).saturating_add(1));
                ov.source_updated_at = Some(now);
            }
        }

        if !newly_added.is_empty() {
            projection.event.sequence = projection.event.sequence.saturating_add(1);
            projection.event.updated_at = now;
            self.notify_external_invitees(&projection.event, newly_added)
                .await;
        }
        let occurrences = materialize_occurrences(
            projection.event.id,
            &projection.event.time,
            &projection.event.recurrence_lines,
            &projection.overrides,
            &target.range,
        )?;
        Ok(ProviderInviteOutcome::Applied(Box::new(
            CalendarEventUpsert {
                event: projection.event,
                source: CalendarEventSource::Rox(source),
                overrides: projection.overrides,
                occurrences,
            },
        )))
    }

    async fn import_event(
        &self,
        _access_token: &str,
        target: &ProviderCalendarTarget,
        source_snapshot: &calendar_events_core::ics::EventSnapshot,
    ) -> Result<ProviderImportOutcome, CalendarProviderError> {
        let held = sqlx::query_scalar!(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM calendar_event_sources s
                JOIN calendar_events e ON e.id = s.event_id
                WHERE s.account_id = $1
                  AND s.calendar_id = $2
                  AND s.source_kind = 'rox'
                  AND e.status <> 'cancelled'
                  AND calendar_meeting_uid(e.ical_uid) = calendar_meeting_uid($3)
            ) AS "held!"
            "#,
            target.account_id,
            target.calendar_id,
            &source_snapshot.ical_uid,
        )
        .fetch_one(&self.pool)
        .await
        .map_err(|err| {
            CalendarProviderError::new(
                CalendarProviderErrorKind::Transient,
                format!("failed to check existing event UID: {err}"),
            )
        })?;
        if held {
            return Ok(ProviderImportOutcome::AlreadyHeld);
        }

        let (owner_email, owner_name) = self
            .load_organizer_identity(target.email_link_id, &target.owner_id)
            .await?;

        let now = Utc::now();
        let event_id = Uuid::now_v7();
        let provider_event_id = format!("rox-evt:{}", Uuid::now_v7());
        let owner_is_organizer = source_snapshot
            .organizer_email
            .as_deref()
            .is_some_and(|org| org.eq_ignore_ascii_case(&owner_email));

        let event = CalendarEvent {
            color_id: None,
            id: event_id,
            owner_id: target.owner_id.clone(),
            ical_uid: source_snapshot.ical_uid.clone(),
            calendar_id: Some(target.calendar_id),
            sources: Vec::new(),
            title: source_snapshot.title.clone(),
            description: source_snapshot.description.clone(),
            location: source_snapshot.location.clone(),
            status: EventStatus::Confirmed,
            visibility: EventVisibility::Default,
            transparency: EventTransparency::Opaque,
            event_type: EventType::Default,
            time: source_snapshot.time.clone(),
            recurrence_lines: source_snapshot.recurrence_lines.clone(),
            organizer_email: source_snapshot.organizer_email.clone(),
            organizer_name: source_snapshot.organizer_name.clone(),
            creator_email: Some(owner_email.clone()),
            creator_name: owner_name.clone(),
            conference_url: None,
            conference_provider: None,
            sequence: source_snapshot.sequence,
            is_read_only: target.is_read_only,
            attendees: vec![CalendarAttendee {
                email: owner_email,
                display_name: owner_name,
                response_status: AttendeeResponseStatus::Accepted,
                is_organizer: owner_is_organizer,
                is_optional: false,
                is_self: true,
                comment: None,
            }],
            reminders: Default::default(),
            guest_policy: GuestPolicy::default(),
            is_snapshot: true,
            viewer_can: ViewerCapabilities::NONE,
            created_at: now,
            updated_at: now,
        };

        let occurrences = materialize_occurrences(
            event.id,
            &event.time,
            &event.recurrence_lines,
            &[],
            &target.range,
        )?;

        Ok(ProviderImportOutcome::Imported(Box::new(
            CalendarEventUpsert {
                event,
                source: CalendarEventSource::Rox(ProviderEventSource {
                    automatic_decline: None,
                    binding: target.binding,
                    email_link_id: target.email_link_id,
                    account_id: target.account_id,
                    calendar_id: target.calendar_id,
                    observed_access_role: target
                        .observed_access_role
                        .clone()
                        .or_else(|| Some("owner".to_string())),
                    provider_event_id,
                    provider_recurring_event_id: None,
                    provider_etag: None,
                    raw_payload: serde_json::json!({}),
                }),
                overrides: Vec::new(),
                occurrences,
            },
        )))
    }

    async fn stop_watch_channel(
        &self,
        _access_token: &str,
        _email_link_id: Uuid,
        _channel_id: &str,
        _resource_id: &str,
    ) -> Result<(), CalendarProviderError> {
        Ok(())
    }
}

fn validate_rox_conference(
    conference: Option<ConferenceChange>,
) -> Result<(), CalendarProviderError> {
    if matches!(
        conference,
        Some(ConferenceChange::GoogleMeet | ConferenceChange::MicrosoftTeams)
    ) {
        return Err(CalendarProviderError::refused(
            "Rox calendars do not support external conference providers",
        ));
    }
    Ok(())
}

fn build_attendees(
    inputs: &[CalendarAttendeeInput],
    organizer_email: &str,
    organizer_name: Option<&str>,
    existing: &[CalendarAttendee],
) -> Vec<CalendarAttendee> {
    let mut seen = HashSet::new();
    let mut attendees = Vec::with_capacity(inputs.len());
    for input in inputs {
        let email = input.email.trim();
        if email.is_empty() || !seen.insert(email.to_ascii_lowercase()) {
            continue;
        }
        let is_organizer = email.eq_ignore_ascii_case(organizer_email);
        let prev = existing
            .iter()
            .find(|candidate| candidate.email.eq_ignore_ascii_case(email));
        let default_status = if is_organizer {
            AttendeeResponseStatus::Accepted
        } else {
            AttendeeResponseStatus::NeedsAction
        };
        attendees.push(CalendarAttendee {
            email: email.to_string(),
            display_name: prev.and_then(|p| p.display_name.clone()).or_else(|| {
                is_organizer
                    .then(|| organizer_name.map(str::to_string))
                    .flatten()
            }),
            response_status: input
                .response_status
                .or_else(|| prev.map(|p| p.response_status))
                .unwrap_or(default_status),
            is_organizer,
            is_optional: input.is_optional,
            is_self: prev.map(|p| p.is_self).unwrap_or(is_organizer),
            comment: prev.and_then(|p| p.comment.clone()),
        });
    }
    attendees
}

fn apply_patch_to_event(event: &mut CalendarEvent, patch: &CalendarEventPatch) {
    if let Some(title) = &patch.title {
        event.title = title.clone();
    }
    if let Some(description) = &patch.description {
        event.description = (!description.is_empty()).then(|| description.clone());
    }
    if let Some(location) = &patch.location {
        event.location = (!location.is_empty()).then(|| location.clone());
    }
    if let Some(time) = &patch.time {
        event.time = time.clone();
    }
    if let Some(visibility) = patch.visibility {
        event.visibility = visibility;
    }
    if let Some(transparency) = patch.transparency {
        event.transparency = transparency;
    }
    if let Some(reminders) = &patch.reminders {
        event.reminders = reminders.clone();
    }
    if patch.conference == Some(ConferenceChange::Removed) {
        event.conference_url = None;
        event.conference_provider = None;
    }
    if let Some(inputs) = &patch.attendees {
        let organizer_email = event
            .organizer_email
            .as_deref()
            .unwrap_or_default()
            .to_string();
        let organizer_name = event.organizer_name.clone();
        event.attendees = build_attendees(
            inputs,
            &organizer_email,
            organizer_name.as_deref(),
            &event.attendees,
        );
    }
}

fn apply_patch_to_override(
    ov: &mut CalendarEventOverride,
    patch: &CalendarEventPatch,
    organizer_email: &str,
    series_attendees: &[CalendarAttendee],
    now: DateTime<Utc>,
) {
    if let Some(title) = &patch.title {
        ov.title = Some(title.clone());
    }
    if let Some(description) = &patch.description {
        ov.description = Some(description.clone());
    }
    if let Some(location) = &patch.location {
        ov.location = Some(location.clone());
    }
    if let Some(time) = &patch.time {
        ov.time = time.clone();
    }
    if let Some(visibility) = patch.visibility {
        ov.visibility = Some(visibility);
    }
    if let Some(transparency) = patch.transparency {
        ov.transparency = Some(transparency);
    }
    if let Some(reminders) = &patch.reminders {
        ov.reminders = Some(reminders.clone());
    }
    if let Some(inputs) = &patch.attendees {
        let existing = ov.attendees.as_deref().unwrap_or(series_attendees);
        ov.attendees = Some(build_attendees(inputs, organizer_email, None, existing));
    }
    ov.status.get_or_insert(EventStatus::Confirmed);
    ov.sequence = Some(ov.sequence.unwrap_or(0).saturating_add(1));
    ov.source_updated_at = Some(now);
}

fn updated_invite_recipients(
    previous: &[CalendarAttendee],
    current: &[CalendarAttendee],
    patch: &CalendarEventPatch,
) -> Vec<String> {
    if patch.time.is_some()
        || patch.title.is_some()
        || patch.location.is_some()
        || patch.description.is_some()
    {
        return current.iter().map(|a| a.email.clone()).collect();
    }
    current
        .iter()
        .filter(|a| {
            !previous
                .iter()
                .any(|old| old.email.eq_ignore_ascii_case(&a.email))
        })
        .map(|a| a.email.clone())
        .collect()
}

fn parse_occurrence_start(value: &str) -> Option<EventStart> {
    if let Ok(instant) = DateTime::parse_from_rfc3339(value) {
        return Some(EventStart::Timed(instant.with_timezone(&Utc)));
    }
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .ok()
        .map(EventStart::AllDay)
}

fn start_instant(start: &EventStart) -> DateTime<Utc> {
    match start {
        EventStart::Timed(instant) => *instant,
        EventStart::AllDay(date) => date
            .and_hms_opt(0, 0, 0)
            .expect("midnight is valid")
            .and_utc(),
    }
}

fn event_start_of(time: &EventTime) -> EventStart {
    match time {
        EventTime::Timed { starts_at, .. } => EventStart::Timed(*starts_at),
        EventTime::AllDay { start_date, .. } => EventStart::AllDay(*start_date),
    }
}

fn occurrence_is_after(cutoff: &EventStart, master_start: &EventStart) -> bool {
    start_instant(cutoff) > start_instant(master_start)
}

fn instance_time_from_master(master_time: &EventTime, start: &EventStart) -> EventTime {
    match (master_time, start) {
        (
            EventTime::Timed {
                starts_at,
                ends_at,
                time_zone,
            },
            EventStart::Timed(instance_start),
        ) => {
            let duration = *ends_at - *starts_at;
            EventTime::Timed {
                starts_at: *instance_start,
                ends_at: *instance_start + duration,
                time_zone: time_zone.clone(),
            }
        }
        (
            EventTime::AllDay {
                start_date,
                end_date,
            },
            EventStart::AllDay(instance_date),
        ) => {
            let duration = *end_date - *start_date;
            EventTime::AllDay {
                start_date: *instance_date,
                end_date: *instance_date + duration,
            }
        }
        _ => master_time.clone(),
    }
}

fn truncate_recurrence_lines(lines: &[String], cutoff: &EventStart) -> Vec<String> {
    let until = match cutoff {
        EventStart::Timed(instant) => (*instant - chrono::Duration::seconds(1))
            .format(COMPACT_INSTANT)
            .to_string(),
        EventStart::AllDay(date) => (*date - chrono::Duration::days(1))
            .format(COMPACT_DATE)
            .to_string(),
    };
    lines
        .iter()
        .map(|line| {
            let Some(params) = line.strip_prefix("RRULE:") else {
                return line.clone();
            };
            let mut kept: Vec<&str> = params
                .split(';')
                .filter(|param| {
                    let upper = param.to_ascii_uppercase();
                    !upper.starts_with("UNTIL=") && !upper.starts_with("COUNT=")
                })
                .collect();
            let until_param = format!("UNTIL={until}");
            kept.push(&until_param);
            format!("RRULE:{}", kept.join(";"))
        })
        .collect()
}

fn parse_rrule_set(
    master_time: &EventTime,
    recurrence_lines: &[String],
) -> Result<RRuleSet, CalendarProviderError> {
    let start_line = match master_time {
        EventTime::AllDay { start_date, .. } => {
            format!("DTSTART;VALUE=DATE:{}", start_date.format(COMPACT_DATE))
        }
        EventTime::Timed {
            starts_at,
            time_zone,
            ..
        } => match time_zone.as_deref().and_then(|z| z.parse::<Tz>().ok()) {
            Some(tz) => format!(
                "DTSTART;TZID={}:{}",
                tz.name(),
                starts_at.with_timezone(&tz).format(COMPACT_DATE_TIME)
            ),
            None => format!("DTSTART:{}", starts_at.format(COMPACT_INSTANT)),
        },
    };
    let raw = format!("{start_line}\n{}", recurrence_lines.join("\n"));
    raw.parse::<RRuleSet>().map_err(|err| {
        CalendarProviderError::new(
            CalendarProviderErrorKind::Permanent,
            format!("invalid recurrence rule: {err}"),
        )
    })
}

fn expand_series_starts(
    master_time: &EventTime,
    recurrence_lines: &[String],
    range: &OccurrenceRange,
) -> Result<Vec<EventStart>, CalendarProviderError> {
    if recurrence_lines.is_empty() {
        return Ok(vec![event_start_of(master_time)]);
    }
    let duration = match master_time {
        EventTime::Timed {
            starts_at, ends_at, ..
        } => *ends_at - *starts_at,
        EventTime::AllDay {
            start_date,
            end_date,
        } => *end_date - *start_date,
    };
    let margin = duration + chrono::Duration::days(1);
    let rules = parse_rrule_set(master_time, recurrence_lines)?
        .after((range.starts_at - margin).with_timezone(&rrule::Tz::UTC))
        .before((range.ends_at + margin).with_timezone(&rrule::Tz::UTC));

    Ok(rules
        .all(MAX_OCCURRENCES)
        .dates
        .into_iter()
        .map(|dt| match master_time {
            EventTime::AllDay { .. } => EventStart::AllDay(dt.date_naive()),
            EventTime::Timed { .. } => EventStart::Timed(dt.with_timezone(&Utc)),
        })
        .collect())
}

fn occurrence_exists_in_series(
    master_time: &EventTime,
    recurrence_lines: &[String],
    overrides: &[CalendarEventOverride],
    target_start: &EventStart,
) -> Result<bool, CalendarProviderError> {
    let key = target_start.occurrence_key();
    if let Some(ov) = overrides.iter().find(|ov| ov.recurrence_id == key) {
        return Ok(ov.status != Some(EventStatus::Cancelled));
    }
    let instant = start_instant(target_start);
    let date = match target_start {
        EventStart::Timed(dt) => dt.date_naive(),
        EventStart::AllDay(d) => *d,
    };
    let probe_range = OccurrenceRange {
        starts_at: instant - chrono::Duration::days(1),
        ends_at: instant + chrono::Duration::days(1),
        start_date: date - chrono::Duration::days(1),
        end_date: date + chrono::Duration::days(1),
    };
    let starts = expand_series_starts(master_time, recurrence_lines, &probe_range)?;
    Ok(starts.iter().any(|candidate| candidate == target_start))
}

fn parse_recurrence_key_start(recurrence_id: &str) -> Option<EventStart> {
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(recurrence_id) {
        return Some(EventStart::Timed(dt.with_timezone(&Utc)));
    }
    if let Ok(date) = chrono::NaiveDate::parse_from_str(recurrence_id, "%Y-%m-%d") {
        return Some(EventStart::AllDay(date));
    }
    None
}

fn prune_stale_overrides(
    master_time: &EventTime,
    recurrence_lines: &[String],
    overrides: &mut Vec<CalendarEventOverride>,
    _range: &OccurrenceRange,
) -> Result<(), CalendarProviderError> {
    if recurrence_lines.is_empty() {
        overrides.clear();
        return Ok(());
    }
    let mut kept = Vec::with_capacity(overrides.len());
    for ov in overrides.drain(..) {
        let Some(target_start) = parse_recurrence_key_start(&ov.recurrence_id) else {
            // Preserve overrides with unrecognized keys rather than silently dropping user edits.
            kept.push(ov);
            continue;
        };
        let instant = start_instant(&target_start);
        let date = match target_start {
            EventStart::Timed(dt) => dt.date_naive(),
            EventStart::AllDay(d) => d,
        };
        let probe_range = OccurrenceRange {
            starts_at: instant - chrono::Duration::days(1),
            ends_at: instant + chrono::Duration::days(1),
            start_date: date - chrono::Duration::days(1),
            end_date: date + chrono::Duration::days(1),
        };
        let starts = expand_series_starts(master_time, recurrence_lines, &probe_range)?;
        if starts
            .iter()
            .any(|candidate| candidate.occurrence_key() == ov.recurrence_id)
        {
            kept.push(ov);
        }
    }
    *overrides = kept;
    Ok(())
}

/// Materialize `CalendarOccurrence` entries for a Rox event over `range`,
/// applying exception overrides and filtering out cancelled instances.
pub(crate) fn materialize_occurrences(
    event_id: Uuid,
    master_time: &EventTime,
    recurrence_lines: &[String],
    overrides: &[CalendarEventOverride],
    range: &OccurrenceRange,
) -> Result<Vec<CalendarOccurrence>, CalendarProviderError> {
    if recurrence_lines.is_empty() {
        if !master_time.overlaps(range) {
            return Ok(Vec::new());
        }
        return Ok(vec![CalendarOccurrence {
            event_id,
            occurrence_key: master_time.occurrence_key(),
            recurrence_id: None,
            time: master_time.clone(),
            is_cancelled: false,
        }]);
    }

    let override_by_key: HashMap<&str, &CalendarEventOverride> = overrides
        .iter()
        .map(|ov| (ov.recurrence_id.as_str(), ov))
        .collect();
    let starts = expand_series_starts(master_time, recurrence_lines, range)?;
    let mut materialized = BTreeMap::new();

    for start in starts {
        let key = start.occurrence_key();
        if let Some(ov) = override_by_key.get(key.as_str()) {
            if ov.status == Some(EventStatus::Cancelled) {
                continue;
            }
            if ov.time.overlaps(range) {
                materialized
                    .entry(key.clone())
                    .or_insert(CalendarOccurrence {
                        event_id,
                        occurrence_key: key.clone(),
                        recurrence_id: Some(key),
                        time: ov.time.clone(),
                        is_cancelled: false,
                    });
            }
            continue;
        }
        let time = instance_time_from_master(master_time, &start);
        if time.overlaps(range) {
            materialized
                .entry(key.clone())
                .or_insert(CalendarOccurrence {
                    event_id,
                    occurrence_key: key.clone(),
                    recurrence_id: Some(key),
                    time,
                    is_cancelled: false,
                });
        }
    }

    // Also include non-cancelled overrides whose original time fell outside
    // the expansion margin but whose replacement time moves into `range`.
    for ov in overrides {
        if ov.status == Some(EventStatus::Cancelled) || !ov.time.overlaps(range) {
            continue;
        }
        materialized
            .entry(ov.recurrence_id.clone())
            .or_insert_with(|| CalendarOccurrence {
                event_id,
                occurrence_key: ov.recurrence_id.clone(),
                recurrence_id: Some(ov.recurrence_id.clone()),
                time: ov.time.clone(),
                is_cancelled: false,
            });
    }

    Ok(materialized.into_values().collect())
}

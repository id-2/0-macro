use std::collections::HashMap;
use std::sync::Mutex;

use super::*;

fn sample_occurrence(
    title: &str,
    visibility: EventVisibility,
    transparency: EventTransparency,
    event_type: EventType,
    status: EventStatus,
) -> RawSharedOccurrence {
    RawSharedOccurrence {
        event_id: Uuid::new_v4(),
        occurrence_key: "occ-1".into(),
        calendar_id: Uuid::new_v4(),
        starts_at: Some(Utc::now()),
        ends_at: Some(Utc::now() + chrono::Duration::hours(1)),
        start_date: None,
        end_date: None,
        title: title.into(),
        description: Some("Secret notes".into()),
        location: Some("Room 42".into()),
        visibility,
        transparency,
        event_type,
        status,
    }
}

#[derive(Default)]
struct InMemorySharingState {
    calendars: HashMap<Uuid, OwnedCalendarMeta>,
    user_emails: HashMap<String, Vec<String>>,
    booking_profiles: HashMap<String, Uuid>,
    shares: HashMap<Uuid, CalendarShare>,
    public_links: HashMap<Uuid, PublicCalendarLink>,
    occurrences: HashMap<Uuid, Vec<RawSharedOccurrence>>,
}

struct InMemorySharingRepo {
    state: Mutex<InMemorySharingState>,
}

impl InMemorySharingRepo {
    fn new(state: InMemorySharingState) -> Self {
        Self {
            state: Mutex::new(state),
        }
    }
}

impl CalendarSharingRepository for InMemorySharingRepo {
    async fn owned_calendar(
        &self,
        owner_user_id: &str,
        calendar_id: Uuid,
    ) -> Result<Option<OwnedCalendarMeta>, CalendarSharingError> {
        let state = self.state.lock().unwrap();
        Ok(state
            .calendars
            .get(&calendar_id)
            .filter(|c| c.owner_user_id == owner_user_id)
            .cloned())
    }

    async fn user_emails(&self, user_id: &str) -> Result<Vec<String>, CalendarSharingError> {
        let state = self.state.lock().unwrap();
        Ok(state.user_emails.get(user_id).cloned().unwrap_or_default())
    }

    async fn resolve_user_id_by_email(
        &self,
        normalized_email: &str,
    ) -> Result<Option<String>, CalendarSharingError> {
        let state = self.state.lock().unwrap();
        Ok(state.user_emails.iter().find_map(|(uid, emails)| {
            emails
                .iter()
                .any(|e| e.eq_ignore_ascii_case(normalized_email))
                .then(|| uid.clone())
        }))
    }

    async fn personal_booking_profile_id(
        &self,
        owner_user_id: &str,
    ) -> Result<Option<Uuid>, CalendarSharingError> {
        let state = self.state.lock().unwrap();
        Ok(state.booking_profiles.get(owner_user_id).copied())
    }

    async fn list_shares_for_calendar(
        &self,
        calendar_id: Uuid,
    ) -> Result<Vec<CalendarShare>, CalendarSharingError> {
        let state = self.state.lock().unwrap();
        Ok(state
            .shares
            .values()
            .filter(|s| s.calendar_id == calendar_id && s.status != CalendarShareStatus::Revoked)
            .cloned()
            .collect())
    }

    async fn get_share(
        &self,
        share_id: Uuid,
    ) -> Result<Option<CalendarShare>, CalendarSharingError> {
        let state = self.state.lock().unwrap();
        Ok(state.shares.get(&share_id).cloned())
    }

    async fn get_share_by_token(
        &self,
        invite_token: &str,
    ) -> Result<Option<CalendarShare>, CalendarSharingError> {
        let state = self.state.lock().unwrap();
        Ok(state
            .shares
            .values()
            .find(|s| s.invite_token == invite_token && s.status != CalendarShareStatus::Revoked)
            .cloned())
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
        let mut state = self.state.lock().unwrap();
        let cal_name = state
            .calendars
            .get(&calendar_id)
            .map(|c| c.calendar_name.clone())
            .unwrap_or_else(|| "Calendar".into());
        let owner_email = state
            .user_emails
            .get(owner_user_id)
            .and_then(|v| v.first().cloned());
        if let Some(existing) = state.shares.values_mut().find(|s| {
            s.calendar_id == calendar_id
                && s.recipient_email.eq_ignore_ascii_case(recipient_email)
                && s.status != CalendarShareStatus::Revoked
        }) {
            existing.role = role;
            if let Some(uid) = recipient_user_id {
                existing.recipient_user_id = Some(uid.into());
            }
            existing.updated_at = Utc::now();
            return Ok(existing.clone());
        }
        let now = Utc::now();
        let share = CalendarShare {
            id: Uuid::new_v4(),
            calendar_id,
            calendar_name: cal_name,
            calendar_color: Some("#3B82F6".into()),
            calendar_time_zone: Some("Europe/Moscow".into()),
            owner_user_id: owner_user_id.into(),
            owner_email,
            recipient_email: recipient_email.into(),
            recipient_user_id: recipient_user_id.map(Into::into),
            role,
            status: CalendarShareStatus::Pending,
            invite_token: invite_token.into(),
            created_at: now,
            updated_at: now,
        };
        state.shares.insert(share.id, share.clone());
        Ok(share)
    }

    async fn update_share_role(
        &self,
        share_id: Uuid,
        role: CalendarShareRole,
    ) -> Result<Option<CalendarShare>, CalendarSharingError> {
        let mut state = self.state.lock().unwrap();
        let Some(share) = state.shares.get_mut(&share_id) else {
            return Ok(None);
        };
        if share.status == CalendarShareStatus::Revoked {
            return Ok(None);
        }
        share.role = role;
        share.updated_at = Utc::now();
        Ok(Some(share.clone()))
    }

    async fn mark_share_accepted(
        &self,
        share_id: Uuid,
        recipient_user_id: &str,
    ) -> Result<Option<CalendarShare>, CalendarSharingError> {
        let mut state = self.state.lock().unwrap();
        let Some(share) = state.shares.get_mut(&share_id) else {
            return Ok(None);
        };
        if share.status == CalendarShareStatus::Revoked {
            return Ok(None);
        }
        share.status = CalendarShareStatus::Accepted;
        share.recipient_user_id = Some(recipient_user_id.into());
        share.updated_at = Utc::now();
        Ok(Some(share.clone()))
    }

    async fn mark_share_revoked(&self, share_id: Uuid) -> Result<bool, CalendarSharingError> {
        let mut state = self.state.lock().unwrap();
        let Some(share) = state.shares.get_mut(&share_id) else {
            return Ok(false);
        };
        if share.status == CalendarShareStatus::Revoked {
            return Ok(false);
        }
        share.status = CalendarShareStatus::Revoked;
        share.updated_at = Utc::now();
        Ok(true)
    }

    async fn list_incoming_shares(
        &self,
        user_id: &str,
        emails: &[String],
    ) -> Result<Vec<CalendarShare>, CalendarSharingError> {
        let state = self.state.lock().unwrap();
        Ok(state
            .shares
            .values()
            .filter(|s| {
                s.status != CalendarShareStatus::Revoked
                    && s.owner_user_id != user_id
                    && (s.recipient_user_id.as_deref() == Some(user_id)
                        || emails
                            .iter()
                            .any(|e| e.eq_ignore_ascii_case(&s.recipient_email)))
            })
            .cloned()
            .collect())
    }

    async fn get_public_link_for_calendar(
        &self,
        calendar_id: Uuid,
    ) -> Result<Option<PublicCalendarLink>, CalendarSharingError> {
        let state = self.state.lock().unwrap();
        Ok(state.public_links.get(&calendar_id).cloned())
    }

    async fn get_enabled_public_link_by_token(
        &self,
        token: &str,
    ) -> Result<Option<PublicCalendarLink>, CalendarSharingError> {
        let state = self.state.lock().unwrap();
        Ok(state
            .public_links
            .values()
            .find(|l| l.token == token && l.enabled)
            .cloned())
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
        let mut state = self.state.lock().unwrap();
        let cal_name = state
            .calendars
            .get(&calendar_id)
            .map(|c| c.calendar_name.clone())
            .unwrap_or_else(|| "Calendar".into());
        let booking_profile_id = state.booking_profiles.get(owner_user_id).copied();
        let now = Utc::now();
        let entry = state
            .public_links
            .entry(calendar_id)
            .and_modify(|existing| {
                existing.enabled = enabled;
                existing.show_event_titles = show_event_titles;
                if regenerate_token {
                    existing.token = token.into();
                }
                existing.updated_at = now;
            })
            .or_insert_with(|| PublicCalendarLink {
                id: Uuid::new_v4(),
                calendar_id,
                calendar_name: cal_name,
                calendar_color: Some("#3B82F6".into()),
                calendar_time_zone: Some("Europe/Moscow".into()),
                owner_user_id: owner_user_id.into(),
                token: token.into(),
                enabled,
                show_event_titles,
                booking_profile_id,
                created_at: now,
                updated_at: now,
            });
        Ok(entry.clone())
    }

    async fn delete_public_link(&self, calendar_id: Uuid) -> Result<bool, CalendarSharingError> {
        let mut state = self.state.lock().unwrap();
        Ok(state.public_links.remove(&calendar_id).is_some())
    }

    async fn list_raw_occurrences_for_calendar(
        &self,
        calendar_id: Uuid,
        _start: DateTime<Utc>,
        _end: DateTime<Utc>,
    ) -> Result<Vec<RawSharedOccurrence>, CalendarSharingError> {
        let state = self.state.lock().unwrap();
        Ok(state
            .occurrences
            .get(&calendar_id)
            .cloned()
            .unwrap_or_default())
    }

    async fn event_privacy_on_calendar(
        &self,
        event_id: Uuid,
        calendar_id: Uuid,
    ) -> Result<Option<bool>, CalendarSharingError> {
        let state = self.state.lock().unwrap();
        let Some(items) = state.occurrences.get(&calendar_id) else {
            return Ok(None);
        };
        Ok(items
            .iter()
            .find(|item| item.event_id == event_id && item.status != EventStatus::Cancelled)
            .map(|item| {
                matches!(
                    item.visibility,
                    EventVisibility::Private | EventVisibility::Confidential
                )
            }))
    }
}

#[test]
fn public_link_defaults_to_busy_only_and_hides_transparent_or_cancelled() {
    let items = vec![
        sample_occurrence(
            "Board sync",
            EventVisibility::Default,
            EventTransparency::Opaque,
            EventType::Default,
            EventStatus::Confirmed,
        ),
        sample_occurrence(
            "Free reminder",
            EventVisibility::Default,
            EventTransparency::Transparent,
            EventType::Default,
            EventStatus::Confirmed,
        ),
        sample_occurrence(
            "Cancelled call",
            EventVisibility::Default,
            EventTransparency::Opaque,
            EventType::Default,
            EventStatus::Cancelled,
        ),
    ];

    let projected = project_shared_occurrences(
        items,
        ShareProjectionMode::Public {
            show_event_titles: false,
        },
    );
    assert_eq!(projected.len(), 1);
    assert_eq!(projected[0].title, None);
    assert_eq!(projected[0].description, None);
    assert_eq!(projected[0].location, None);
    assert!(projected[0].is_busy_only);
    assert!(!projected[0].can_edit);
}

#[test]
fn public_link_with_titles_reveals_normal_titles_but_masks_private_and_details() {
    let items = vec![
        sample_occurrence(
            "Product demo",
            EventVisibility::Default,
            EventTransparency::Opaque,
            EventType::Default,
            EventStatus::Confirmed,
        ),
        sample_occurrence(
            "Doctor visit",
            EventVisibility::Private,
            EventTransparency::Opaque,
            EventType::Default,
            EventStatus::Confirmed,
        ),
    ];

    let projected = project_shared_occurrences(
        items,
        ShareProjectionMode::Public {
            show_event_titles: true,
        },
    );
    assert_eq!(projected.len(), 2);
    assert_eq!(projected[0].title.as_deref(), Some("Product demo"));
    assert_eq!(projected[0].description, None);
    assert_eq!(projected[0].location, None);
    assert!(!projected[0].is_busy_only);
    assert!(!projected[0].can_edit);

    assert_eq!(projected[1].title, None);
    assert!(projected[1].is_busy_only);
}

#[test]
fn personal_view_and_edit_roles_enforce_can_edit_and_private_masking() {
    let items = vec![
        sample_occurrence(
            "Team standup",
            EventVisibility::Default,
            EventTransparency::Opaque,
            EventType::Default,
            EventStatus::Confirmed,
        ),
        sample_occurrence(
            "Confidential 1:1",
            EventVisibility::Confidential,
            EventTransparency::Opaque,
            EventType::Default,
            EventStatus::Confirmed,
        ),
    ];

    let viewed = project_shared_occurrences(
        items.clone(),
        ShareProjectionMode::Personal(CalendarShareRole::View),
    );
    assert_eq!(viewed[0].title.as_deref(), Some("Team standup"));
    assert_eq!(viewed[0].description.as_deref(), Some("Secret notes"));
    assert!(!viewed[0].can_edit);
    assert_eq!(viewed[1].title, None);
    assert!(viewed[1].is_busy_only);

    let edited = project_shared_occurrences(
        items,
        ShareProjectionMode::Personal(CalendarShareRole::Edit),
    );
    assert!(edited[0].can_edit);
    assert!(!edited[1].can_edit);
    assert!(edited[1].is_busy_only);
}

#[test]
fn normalize_recipient_email_rejects_malformed_and_normalizes_case() {
    assert_eq!(
        normalize_recipient_email("  Alice@Rox.One ").unwrap(),
        "alice@rox.one"
    );
    assert!(normalize_recipient_email("not-an-email").is_err());
    assert!(normalize_recipient_email("user@localhost").is_err());
    assert!(normalize_recipient_email("bad email@rox.one").is_err());
}

#[tokio::test]
async fn sharing_service_enforces_rbac_accept_edit_scope_and_public_revocation() {
    let owner_id = "macro|alice@rox.one";
    let recipient_id = "macro|bob@rox.one";
    let stranger_id = "macro|eve@rox.one";
    let cal_id = Uuid::new_v4();
    let other_cal_id = Uuid::new_v4();
    let booking_profile_id = Uuid::new_v4();

    let mut normal_event = sample_occurrence(
        "Design sync",
        EventVisibility::Default,
        EventTransparency::Opaque,
        EventType::Default,
        EventStatus::Confirmed,
    );
    normal_event.calendar_id = cal_id;
    let mut private_event = sample_occurrence(
        "Personal therapy",
        EventVisibility::Private,
        EventTransparency::Opaque,
        EventType::Default,
        EventStatus::Confirmed,
    );
    private_event.calendar_id = cal_id;
    let mut unrelated_event = sample_occurrence(
        "Other calendar event",
        EventVisibility::Default,
        EventTransparency::Opaque,
        EventType::Default,
        EventStatus::Confirmed,
    );
    unrelated_event.calendar_id = other_cal_id;

    let mut state = InMemorySharingState::default();
    state.calendars.insert(
        cal_id,
        OwnedCalendarMeta {
            calendar_id: cal_id,
            calendar_name: "Alice Primary".into(),
            owner_user_id: owner_id.into(),
        },
    );
    state.calendars.insert(
        other_cal_id,
        OwnedCalendarMeta {
            calendar_id: other_cal_id,
            calendar_name: "Alice Private Cal".into(),
            owner_user_id: owner_id.into(),
        },
    );
    state
        .user_emails
        .insert(owner_id.into(), vec!["alice@rox.one".into()]);
    state
        .user_emails
        .insert(recipient_id.into(), vec!["bob@rox.one".into()]);
    state
        .user_emails
        .insert(stranger_id.into(), vec!["eve@rox.one".into()]);
    state
        .booking_profiles
        .insert(owner_id.into(), booking_profile_id);
    state
        .occurrences
        .insert(cal_id, vec![normal_event.clone(), private_event.clone()]);
    state
        .occurrences
        .insert(other_cal_id, vec![unrelated_event.clone()]);

    let service = CalendarSharingServiceImpl::new(InMemorySharingRepo::new(state));
    let start = Utc::now() - chrono::Duration::days(1);
    let end = Utc::now() + chrono::Duration::days(7);

    // Non-owner cannot view settings or share.
    assert!(matches!(
        service.get_settings(stranger_id, cal_id).await,
        Err(CalendarSharingError::Forbidden(_))
    ));
    // Owner cannot share with self.
    assert!(matches!(
        service
            .create_share(owner_id, cal_id, "ALICE@rox.one", CalendarShareRole::View)
            .await,
        Err(CalendarSharingError::Invalid(_))
    ));

    // Owner invites Bob with `view`.
    let share = service
        .create_share(owner_id, cal_id, "bob@rox.one", CalendarShareRole::View)
        .await
        .unwrap();
    assert_eq!(share.status, CalendarShareStatus::Pending);

    // Pending share cannot be read until accepted.
    assert!(matches!(
        service
            .list_shared_occurrences(recipient_id, share.id, start, end)
            .await,
        Err(CalendarSharingError::Forbidden(_))
    ));

    // Stranger cannot accept Bob's invite.
    assert!(matches!(
        service.accept_share(stranger_id, share.id).await,
        Err(CalendarSharingError::Forbidden(_))
    ));

    // Bob accepts via invite token.
    let accepted = service
        .accept_share_by_token(recipient_id, &share.invite_token)
        .await
        .unwrap();
    assert_eq!(accepted.status, CalendarShareStatus::Accepted);

    // Bob reads events under `view`: sees normal title, private is masked, read-only.
    let occs = service
        .list_shared_occurrences(recipient_id, share.id, start, end)
        .await
        .unwrap();
    assert_eq!(occs.len(), 2);
    assert_eq!(occs[0].title.as_deref(), Some("Design sync"));
    assert!(!occs[0].can_edit);
    assert_eq!(occs[1].title, None);

    // `view` share CANNOT write.
    assert!(matches!(
        service.authorize_shared_write(recipient_id, share.id).await,
        Err(CalendarSharingError::Forbidden(_))
    ));

    // Owner upgrades Bob to `edit`.
    let upgraded = service
        .update_share_role(owner_id, share.id, CalendarShareRole::Edit)
        .await
        .unwrap();
    assert_eq!(upgraded.role, CalendarShareRole::Edit);

    // Bob can write on `cal_id` and modify `normal_event`, but NOT `private_event` or `unrelated_event`.
    let target = service
        .authorize_shared_event_write(recipient_id, share.id, normal_event.event_id)
        .await
        .unwrap();
    assert_eq!(target.owner_user_id, owner_id);
    assert_eq!(target.calendar_id, cal_id);

    assert!(matches!(
        service
            .authorize_shared_event_write(recipient_id, share.id, private_event.event_id)
            .await,
        Err(CalendarSharingError::Forbidden(_))
    ));
    assert!(matches!(
        service
            .authorize_shared_event_write(recipient_id, share.id, unrelated_event.event_id)
            .await,
        Err(CalendarSharingError::NotFound)
    ));

    // Public calendar link: busy-only by default, then show titles, then revoke -> NotFound.
    let link = service
        .upsert_public_link(owner_id, cal_id, true, false, false)
        .await
        .unwrap();
    assert!(link.enabled);
    assert!(!link.show_event_titles);
    assert_eq!(link.booking_profile_id, Some(booking_profile_id));

    let busy_feed = service
        .get_public_calendar_feed(&link.token, start, end)
        .await
        .unwrap();
    assert!(!busy_feed.show_event_titles);
    assert_eq!(busy_feed.occurrences.len(), 2);
    assert!(
        busy_feed
            .occurrences
            .iter()
            .all(|o| o.title.is_none() && o.is_busy_only)
    );

    let titles_link = service
        .upsert_public_link(owner_id, cal_id, true, true, false)
        .await
        .unwrap();
    assert_eq!(titles_link.token, link.token);
    let titles_feed = service
        .get_public_calendar_feed(&titles_link.token, start, end)
        .await
        .unwrap();
    assert_eq!(
        titles_feed.occurrences[0].title.as_deref(),
        Some("Design sync")
    );
    assert_eq!(titles_feed.occurrences[1].title, None);

    service.revoke_public_link(owner_id, cal_id).await.unwrap();
    assert!(matches!(
        service
            .get_public_calendar_feed(&link.token, start, end)
            .await,
        Err(CalendarSharingError::NotFound)
    ));

    // Stranger cannot revoke Bob's share; Bob can leave.
    assert!(matches!(
        service.revoke_share(stranger_id, share.id).await,
        Err(CalendarSharingError::Forbidden(_))
    ));
    service.revoke_share(recipient_id, share.id).await.unwrap();
    assert!(
        service
            .list_incoming_shares(recipient_id)
            .await
            .unwrap()
            .is_empty()
    );
}

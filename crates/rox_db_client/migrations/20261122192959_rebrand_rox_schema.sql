ALTER TABLE macro_user_email_verification RENAME TO rox_user_email_verification;
ALTER TABLE macro_user_info RENAME TO rox_user_info;
ALTER TABLE macro_user_links RENAME TO rox_user_links;
ALTER TABLE macro_user_voice RENAME TO rox_user_voice;
ALTER TABLE macro_user RENAME TO rox_user;
ALTER TABLE team_joined_macro_email RENAME TO team_joined_rox_email;
ALTER TABLE account_merge_request RENAME COLUMN macro_user_id TO rox_user_id;
ALTER TABLE account_merge_request RENAME COLUMN to_merge_macro_user_id TO to_merge_rox_user_id;
ALTER TABLE "User" RENAME COLUMN macro_user_id TO rox_user_id;
ALTER TABLE ai_funding_reservation RENAME COLUMN macro_absorbed TO rox_absorbed;
ALTER TABLE email_messages RENAME COLUMN body_macro TO body_rox;
ALTER TABLE email_links RENAME COLUMN macro_id TO rox_id;
ALTER TABLE email_send_attempts RENAME COLUMN restore_body_macro TO restore_body_rox;
ALTER TABLE enterprise_member_state RENAME COLUMN macro_user_id TO rox_user_id;
ALTER TABLE github_links RENAME COLUMN macro_id TO rox_id;
ALTER TABLE import_entity_written RENAME COLUMN macro_id TO rox_id;
ALTER TABLE in_progress_user_link RENAME COLUMN macro_user_id TO rox_user_id;
ALTER TABLE rox_user_email_verification RENAME COLUMN macro_user_id TO rox_user_id;
ALTER TABLE rox_user_info RENAME COLUMN macro_user_id TO rox_user_id;
ALTER TABLE in_progress_email_link RENAME COLUMN macro_user_id TO rox_user_id;
ALTER TABLE rox_user_links RENAME COLUMN primary_macro_id TO primary_rox_id;
ALTER TABLE rox_user_links RENAME COLUMN child_macro_id TO child_rox_id;
ALTER TABLE rox_user_voice RENAME COLUMN macro_user_id TO rox_user_id;
ALTER TABLE promoted_shared_mailboxes RENAME COLUMN macro_id TO rox_id;
ALTER TABLE rox_identity_binding RENAME COLUMN macro_user_id TO rox_user_id;
ALTER TABLE stripe_audit_mismatch RENAME COLUMN macro_value TO rox_value;

CREATE OR REPLACE FUNCTION public.clear_terminal_email_send_content()
 RETURNS trigger
 LANGUAGE plpgsql
AS $function$
BEGIN
    IF NEW.sent OR NEW.cancelled THEN
        -- A legacy request without a digest becomes an unsupported-version
        -- identity: late admission fails closed rather than retaining its body.
        NEW.request := email_send_attempt_identity(NEW.request);
        NEW.prepared_content := NULL;
        NEW.restore_body_html := NULL;
        NEW.restore_body_text := NULL;
        NEW.restore_body_rox := NULL;
    END IF;
    RETURN NEW;
END;
$function$;


CREATE OR REPLACE FUNCTION public.crm_email_thread_allowed(crm_team uuid, email_thread uuid)
 RETURNS boolean
 LANGUAGE sql
 STABLE
AS $function$
    SELECT EXISTS (
        SELECT 1 FROM email_threads t
        JOIN email_links l ON l.id = t.link_id AND l.is_primary AND l.deleting_at IS NULL
        JOIN crm_email_consent consent
          ON consent.team_id = crm_team AND consent.user_id = l.rox_id
         AND consent.link_id = l.id AND consent.enabled
        JOIN team_user member ON member.team_id = crm_team AND member.user_id = l.rox_id
        WHERE t.id = email_thread
          AND EXISTS (
              SELECT 1 FROM email_messages m
              WHERE m.thread_id = t.id AND NOT m.is_draft
          )
          AND NOT EXISTS (
              SELECT 1 FROM (
                  SELECT ec.email_address FROM email_messages m
                  JOIN email_contacts ec ON ec.id = m.from_contact_id
                  WHERE m.thread_id = t.id AND NOT m.is_draft
                  UNION
                  SELECT ec.email_address FROM email_messages m
                  JOIN email_message_recipients r ON r.message_id = m.id
                  JOIN email_contacts ec ON ec.id = r.contact_id
                  WHERE m.thread_id = t.id AND NOT m.is_draft
              ) participant
              WHERE crm_email_domain_blocked(crm_team, l.rox_id, split_part(participant.email_address, '@', 2))
          )
    )
$function$;


CREATE OR REPLACE FUNCTION public.email_links_preserve_legacy_primary()
 RETURNS trigger
 LANGUAGE plpgsql
AS $function$
BEGIN
    IF NEW.is_primary IS NULL THEN
        NEW.is_primary := NEW.provider = 'ROX'
            OR (NEW.rox_id = 'macro|' || lower(NEW.email_address::text)
                AND NOT EXISTS (
                    SELECT 1 FROM email_links AS rox
                    WHERE rox.rox_id = NEW.rox_id AND rox.provider = 'ROX'
                ));
    ELSIF TG_OP = 'UPDATE'
        AND NEW.is_primary IS NOT DISTINCT FROM OLD.is_primary
        AND (OLD.rox_id IS DISTINCT FROM NEW.rox_id
            OR OLD.email_address IS DISTINCT FROM NEW.email_address)
    THEN
        NEW.is_primary := NEW.rox_id = 'macro|' || lower(NEW.email_address::text)
            AND NOT EXISTS (
                SELECT 1 FROM email_links AS rox
                WHERE rox.rox_id = NEW.rox_id AND rox.provider = 'ROX'
            );
    END IF;
    IF NEW.is_primary THEN
        -- Retiring the previous primary is an ordinary is_primary update, so the
        -- demoted row keeps its own consent lifecycle.
        UPDATE email_links
        SET is_primary = false
        WHERE rox_id = NEW.rox_id AND id <> NEW.id AND is_primary;
    END IF;
    RETURN NEW;
END;
$function$;


CREATE OR REPLACE FUNCTION public.preserve_deleted_email_send_delivery()
 RETURNS trigger
 LANGUAGE plpgsql
AS $function$
DECLARE
    scheduled email_scheduled_messages%ROWTYPE;
BEGIN
    -- DELETE already owns the message lock shared with admission/cancellation.
    -- Explicit inbox removal revokes delivery authority; permit batched purge
    -- while the link is marked deleting, and direct parent FK cascades.
    IF NOT OLD.is_sent AND EXISTS (SELECT 1 FROM email_links
                                  WHERE id = OLD.link_id AND deleting_at IS NULL)
       AND EXISTS (SELECT 1 FROM email_send_attempts
                   WHERE message_id = OLD.id AND link_id = OLD.link_id
                     AND NOT cancelled AND NOT sent) THEN
        INSERT INTO email_deferred_message_deletions (message_id, provider_id, draft_generation)
        VALUES (OLD.id, OLD.provider_id, OLD.draft_generation)
        ON CONFLICT (message_id) DO UPDATE
            SET provider_id = EXCLUDED.provider_id, draft_generation = EXCLUDED.draft_generation;
        -- Stop before compacting content or cascading to jobs and attachments.
        RETURN NULL;
    END IF;
    -- Match the worker's message -> schedule lock order. If submission is racing
    -- deletion, either we observe its boundary or its subsequent UPDATE finds no row.
    SELECT * INTO scheduled FROM email_scheduled_messages
    WHERE message_id = OLD.id AND link_id = OLD.link_id FOR UPDATE;

    IF OLD.is_sent OR COALESCE(scheduled.sent, FALSE) THEN
        UPDATE email_send_attempts SET sent = TRUE
        WHERE message_id = OLD.id AND link_id = OLD.link_id
          AND NOT cancelled AND NOT sent;
    ELSIF scheduled.delivery_status <> 'failed' AND (
        scheduled.delivery_started_at IS NOT NULL
        OR scheduled.delivery_status = 'unconfirmed'
        OR (scheduled.processing AND scheduled.delivery_claim_id IS NULL)
    ) THEN
        UPDATE email_send_attempts SET delivery_unconfirmed = TRUE
        WHERE message_id = OLD.id AND link_id = OLD.link_id
          AND NOT cancelled AND NOT sent;
    END IF;
    UPDATE email_send_attempts
    SET request = email_send_attempt_identity(request), prepared_content = NULL,
        restore_body_html = NULL, restore_body_text = NULL, restore_body_rox = NULL
    WHERE message_id = OLD.id AND link_id = OLD.link_id;
    RETURN OLD;
END;
$function$;


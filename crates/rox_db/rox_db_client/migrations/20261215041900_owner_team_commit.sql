SET LOCAL lock_timeout = '3s';

-- Legacy staged jobs did not record that billing, roles and channels succeeded.
ALTER TABLE team_join_notification_outbox
    ADD COLUMN recoverable boolean NOT NULL DEFAULT false,
    ADD COLUMN personal_plan_customer text;
CREATE INDEX team_join_notification_recovery_due
    ON team_join_notification_outbox (available_at, id)
    WHERE NOT confirmed AND recoverable;

ALTER TABLE owner_invitations ADD COLUMN team_inviter_profile text;

-- Native macro.teams events, separate from provisioning's domain_outbox.
CREATE TABLE owner_team_event_outbox (
    id uuid PRIMARY KEY,
    sequence bigint GENERATED ALWAYS AS IDENTITY,
    team_id uuid NOT NULL,
    payload jsonb NOT NULL,
    available_at timestamptz NOT NULL DEFAULT now(),
    lease_id uuid
);
CREATE INDEX owner_team_event_outbox_due
    ON owner_team_event_outbox (available_at, id);
CREATE INDEX owner_team_event_outbox_team_order
    ON owner_team_event_outbox (team_id, sequence);

-- Computer rows intentionally have no team FK, so that cleanup can outlive a
-- hard-deleted team. Reserve the active team row before allocating capacity;
-- owner archive takes its exclusive lock before looking for computers.
CREATE FUNCTION require_active_team_for_computer() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
    archived timestamptz;
BEGIN
    SELECT archived_at INTO archived FROM team WHERE id = NEW.team_id FOR SHARE;
    IF archived IS NOT NULL THEN
        RAISE EXCEPTION 'team is archived' USING ERRCODE = '23514', CONSTRAINT = 'active_team_for_computer';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER computer_reservation_requires_active_team
    BEFORE INSERT OR UPDATE OF team_id ON computer_reservation
    FOR EACH ROW EXECUTE FUNCTION require_active_team_for_computer();
CREATE TRIGGER hosted_runtime_requires_active_team
    BEFORE INSERT OR UPDATE OF team_id ON hosted_runtime
    FOR EACH ROW EXECUTE FUNCTION require_active_team_for_computer();

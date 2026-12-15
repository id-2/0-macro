SET LOCAL lock_timeout = '3s';

-- A workspace is the existing team. Archiving retains its identity, not a live owner seat.
ALTER TABLE team ADD COLUMN archived_at timestamptz,
    ADD COLUMN workspace_version bigint NOT NULL DEFAULT 1,
    DROP CONSTRAINT team_owner_id_unique;
CREATE UNIQUE INDEX team_owner_id_unique ON team(owner_id) WHERE archived_at IS NULL;

-- Historical attribution survives deletion of either live entity. A withdrawal has its
-- own version too: a delayed grant must never supersede the withdrawal on a replica.
CREATE SEQUENCE owner_team_membership_version;
CREATE TABLE owner_team_membership_history (
    version bigint PRIMARY KEY DEFAULT nextval('owner_team_membership_version'),
    account_id uuid NOT NULL,
    team_id uuid NOT NULL,
    user_profile_id text,
    role text NOT NULL CHECK (role IN ('owner', 'admin', 'member')),
    valid_from timestamptz NOT NULL,
    valid_until timestamptz,
    ended_version bigint,
    CHECK (valid_until >= valid_from),
    CHECK ((valid_until IS NULL) = (ended_version IS NULL))
);
CREATE UNIQUE INDEX owner_team_membership_current ON owner_team_membership_history(account_id)
    WHERE valid_until IS NULL;
CREATE INDEX owner_team_membership_by_team ON owner_team_membership_history(team_id, version DESC);
CREATE INDEX owner_team_membership_by_account ON owner_team_membership_history(account_id, version DESC);

-- Keep the snapshot and trigger installation atomic with respect to both writers.
LOCK TABLE team_user, account_user_links IN SHARE ROW EXCLUSIVE MODE;

-- Older installations enforce one team per profile, not per account. Report every
-- conflicting seat; neither primary status nor a more privileged role breaks a tie.
CREATE VIEW owner_team_membership_conflicts AS
SELECT l.account_id, m.team_id, l.rox_user_id AS subject, m.team_role
FROM account_user_links l JOIN team_user m ON m.user_id = l.user_profile_id
WHERE EXISTS (
    SELECT 1 FROM account_user_links other JOIN team_user seat ON seat.user_id = other.user_profile_id
    WHERE other.account_id = l.account_id AND other.user_profile_id <> l.user_profile_id
);
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM owner_team_membership_conflicts) THEN
        RAISE WARNING 'Accounts with multiple team seats excluded from membership attribution'
            USING HINT = 'Inspect SELECT * FROM owner_team_membership_conflicts. Explicitly end the extra seats before managing these teams.';
    END IF;
END;
$$;

-- Start only unambiguous intervals, and only from the first observation.
INSERT INTO owner_team_membership_history(account_id, team_id, user_profile_id, role, valid_from)
SELECT l.account_id, m.team_id, m.user_id, m.team_role::text, statement_timestamp()
FROM team_user m JOIN account_user_links l ON l.user_profile_id = m.user_id
WHERE NOT EXISTS (SELECT 1 FROM owner_team_membership_conflicts c WHERE c.account_id = l.account_id);

-- A seat writer already holds team_user. Never UPDATE the parent team from its
-- trigger: management locks in the opposite order, and a move must not wait on
-- the source team. Include withdrawals in the version used for confirmations.
CREATE INDEX owner_team_membership_revision ON owner_team_membership_history
    (team_id, (COALESCE(ended_version,version)) DESC);
CREATE VIEW owner_workspace_state AS
SELECT t.id, t.name, t.archived_at,
       t.workspace_version + COALESCE((
           SELECT COALESCE(h.ended_version,h.version) FROM owner_team_membership_history h
           WHERE h.team_id=t.id ORDER BY COALESCE(h.ended_version,h.version) DESC LIMIT 1
       ),0) AS version,
       CASE WHEN t.archived_at IS NULL AND a.status='active' AND u.id IS NOT NULL
            AND NOT EXISTS (SELECT 1 FROM team_user other WHERE other.team_id=t.id
                            AND other.team_role='owner' AND other.user_id<>t.owner_id)
            THEN l.account_id END AS owner_account_id,
       EXISTS (SELECT 1 FROM owner_team_membership_conflicts c WHERE c.team_id=t.id) AS membership_conflict
FROM team t
LEFT JOIN team_user m ON m.team_id=t.id AND m.user_id=t.owner_id AND m.team_role='owner'
LEFT JOIN account_user_links l ON l.user_profile_id=m.user_id
LEFT JOIN accounts a ON a.id=l.account_id
LEFT JOIN "User" u ON u.id=m.user_id AND u.rox_user_id=l.rox_user_id AND NOT u."isAgent";

-- Older provisioning workers do not filter by event type and acknowledge even
-- events they did not dispatch. Only the membership publisher can acknowledge
-- these rows; the legacy UPDATE becomes a no-op during a rolling upgrade.
CREATE FUNCTION owner_guard_team_membership_ack() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF current_setting('rox.team_membership_outbox_ack', true) IS DISTINCT FROM 'on' THEN
        RETURN NULL;
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER owner_guard_team_membership_ack BEFORE UPDATE OF published_at ON domain_outbox
    FOR EACH ROW WHEN (OLD.event_type = 'team.membership.changed' AND OLD.published_at IS NULL
                       AND NEW.published_at IS NOT NULL)
    EXECUTE FUNCTION owner_guard_team_membership_ack();

-- Call only after successful delivery. The opt-in applies within this function
-- and is restored on return; it does not leak to other updates on the connection.
 CREATE FUNCTION owner_acknowledge_team_membership_event(event_id uuid, delivered_at timestamptz)
RETURNS boolean LANGUAGE sql STRICT SET rox.team_membership_outbox_ack = 'on' AS $$
    WITH acknowledged AS (
        UPDATE domain_outbox SET published_at = delivered_at
        WHERE id = event_id AND event_type = 'team.membership.changed' AND published_at IS NULL
        RETURNING id
    )
    SELECT EXISTS (SELECT 1 FROM acknowledged);
$$;

CREATE FUNCTION owner_record_team_membership(person uuid, workspace uuid, new_profile text, new_role text)
RETURNS void LANGUAGE plpgsql AS $$
DECLARE
    revision bigint := nextval('owner_team_membership_version');
    changed_at timestamptz := clock_timestamp();
BEGIN
    UPDATE owner_team_membership_history SET valid_until = changed_at, ended_version = revision
    WHERE account_id = person AND team_id = workspace AND valid_until IS NULL;
    IF new_role IS NOT NULL THEN
        INSERT INTO owner_team_membership_history(version, account_id, team_id, user_profile_id, role, valid_from)
        VALUES (revision, person, workspace, new_profile, new_role, changed_at);
    END IF;
    INSERT INTO domain_outbox(id, event_type, event_version, aggregate_id, payload)
    VALUES (gen_random_uuid(), 'team.membership.changed', 1, person,
            jsonb_build_object('account_id',person,'team_id',workspace,'role',new_role,'version',revision));
END;
$$;

-- Reconcile against the final statement state, including UPSERT and cascading
-- deletes. Ending a legacy conflict starts the remaining seat at resolution time.
CREATE FUNCTION owner_sync_team_membership(person uuid, joining boolean)
RETURNS void LANGUAGE plpgsql AS $$
DECLARE
    seat record;
    previous record;
BEGIN
    SELECT m.team_id, m.user_id AS user_profile_id, m.team_role::text AS role, count(*) OVER () AS seats INTO seat
    FROM account_user_links l JOIN team_user m ON m.user_id = l.user_profile_id
    WHERE l.account_id = person LIMIT 1;
    IF seat.seats > 1 THEN
        IF joining THEN
            RAISE EXCEPTION 'account already has a team seat'
                USING ERRCODE = '23505', CONSTRAINT = 'owner_team_membership_current';
        END IF;
        RETURN;
    END IF;
    SELECT team_id, user_profile_id, role INTO previous FROM owner_team_membership_history
    WHERE account_id = person AND valid_until IS NULL;
    IF previous.team_id IS NOT NULL AND previous.team_id IS DISTINCT FROM seat.team_id THEN
        PERFORM owner_record_team_membership(person, previous.team_id, NULL, NULL);
    END IF;
    IF seat.team_id IS NOT NULL
       AND (previous.team_id, previous.user_profile_id, previous.role)
           IS DISTINCT FROM (seat.team_id, seat.user_profile_id, seat.role) THEN
        PERFORM owner_record_team_membership(person, seat.team_id, seat.user_profile_id, seat.role);
    END IF;
END;
$$;

CREATE FUNCTION owner_track_team_membership() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
    old_profile text;
    new_profile text;
    old_person uuid;
    new_person uuid;
BEGIN
    IF TG_TABLE_NAME = 'team_user' THEN
        IF TG_OP = 'UPDATE' AND (OLD.user_id, OLD.team_id, OLD.team_role) = (NEW.user_id, NEW.team_id, NEW.team_role) THEN
            RETURN NULL;
        END IF;
        -- Only admission needs the destination lock. Archive holds FOR UPDATE
        -- before removing seats; a delayed admission must see the archived row.
        IF TG_OP = 'INSERT' OR (TG_OP = 'UPDATE' AND NEW.team_id <> OLD.team_id) THEN
            PERFORM 1 FROM team WHERE id = NEW.team_id AND archived_at IS NULL FOR KEY SHARE;
            IF NOT FOUND THEN
                RAISE EXCEPTION 'inactive team' USING ERRCODE = '23514';
            END IF;
        END IF;
        old_profile := OLD.user_id;
        new_profile := NEW.user_id;
    ELSE
        IF TG_OP = 'UPDATE' AND (OLD.account_id, OLD.user_profile_id) = (NEW.account_id, NEW.user_profile_id) THEN
            RETURN NULL;
        END IF;
        old_profile := OLD.user_profile_id;
        new_profile := NEW.user_profile_id;
        old_person := OLD.account_id;
        new_person := NEW.account_id;
    END IF;

    -- The seat and its link can be inserted concurrently, in either order. The
    -- profile lock covers the absent row; the account lock covers other aliases.
    PERFORM pg_advisory_xact_lock(hashtextextended('owner-team-seat:' || profile, 0))
    FROM (SELECT DISTINCT unnest(ARRAY[old_profile, new_profile]) AS profile) p
    WHERE profile IS NOT NULL ORDER BY profile;
    IF TG_TABLE_NAME = 'team_user' THEN
        SELECT account_id INTO old_person FROM account_user_links WHERE user_profile_id = old_profile;
        SELECT account_id INTO new_person FROM account_user_links WHERE user_profile_id = new_profile;
    END IF;
    PERFORM 1 FROM accounts WHERE id IN (old_person, new_person) ORDER BY id FOR NO KEY UPDATE;
    IF old_person IS NOT NULL AND old_person IS DISTINCT FROM new_person THEN
        PERFORM owner_sync_team_membership(old_person, false);
    END IF;
    IF new_person IS NOT NULL THEN
        PERFORM owner_sync_team_membership(new_person,
            old_person IS DISTINCT FROM new_person OR old_profile IS DISTINCT FROM new_profile);
    END IF;
    RETURN NULL;
END;
$$;
CREATE TRIGGER owner_track_team_seat AFTER INSERT OR UPDATE OF user_id, team_id, team_role OR DELETE ON team_user
    FOR EACH ROW EXECUTE FUNCTION owner_track_team_membership();
CREATE TRIGGER owner_track_team_link AFTER INSERT OR UPDATE OF user_profile_id, account_id OR DELETE ON account_user_links
    FOR EACH ROW EXECUTE FUNCTION owner_track_team_membership();

-- An archived drive remains readable. Releases and settling a previous reservation
-- are allowed, but even a delayed writer may not increase its total footprint.
CREATE FUNCTION owner_guard_archived_drive() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS (SELECT 1 FROM team WHERE id=NEW.owner_id AND archived_at IS NOT NULL) THEN
        RAISE EXCEPTION 'archived workspace is read only' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER owner_guard_archived_drive BEFORE UPDATE OF used_bytes, reserved_bytes ON storage_accounts
    FOR EACH ROW WHEN (NEW.owner_kind = 'team' AND
        NEW.used_bytes::numeric + NEW.reserved_bytes > OLD.used_bytes::numeric + OLD.reserved_bytes)
    EXECUTE FUNCTION owner_guard_archived_drive();

-- Job details are private. Keep only the reference and the two seats whose loss
-- makes a still-open job orphaned; never copy the repository, prompt or report.
CREATE VIEW owner_team_open_jobs AS
SELECT r.team_id, u.rox_user_id AS agent_id, j.job_id, j.status,
       a.created_by, r.agent_user_id,
       (creator.user_id IS NULL OR agent.user_id IS NULL) AS orphaned
FROM agent_repos r JOIN agent_job_index j USING (agent_user_id)
JOIN "User" u ON u.id = r.agent_user_id
LEFT JOIN team_agents a ON a.user_id = r.agent_user_id AND a.team_id = r.team_id
LEFT JOIN team_user creator ON creator.team_id = r.team_id AND creator.user_id = a.created_by
LEFT JOIN team_user agent ON agent.team_id = r.team_id AND agent.user_id = r.agent_user_id
WHERE j.status IN ('queued','running','blocked','paused');

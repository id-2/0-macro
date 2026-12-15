SET LOCAL lock_timeout = '3s';

-- A grant is not a purchase. Never change accounts.plan_tier, a seat, a role,
-- a Stripe customer, or a payment record to express a manual entitlement.
CREATE TABLE owner_plan_assignments (
    assignment_id uuid PRIMARY KEY,
    account_id uuid NOT NULL REFERENCES accounts(id),
    plan_tier text NOT NULL CHECK (plan_tier IN ('rox_pilot','premium','business','max')),
    starts_at timestamptz NOT NULL,
    ends_at timestamptz NOT NULL CHECK (ends_at > starts_at),
    created_at timestamptz NOT NULL DEFAULT now(),
    created_by uuid NOT NULL,
    revoked_at timestamptz,
    revoke_command_id uuid UNIQUE,
    CHECK ((revoked_at IS NULL) = (revoke_command_id IS NULL))
);
CREATE INDEX owner_plan_assignments_account ON owner_plan_assignments(account_id, starts_at DESC);

-- Current subscription evidence follows RolesTeamsEntitlementSource and
-- PlanTier::from_roles; a canceled team retaining a subscription ID is not paid.
-- Use the primary profile only. No email join or implicit account merge.
CREATE VIEW owner_subscription AS
SELECT a.id AS account_id,
       coalesce(seat.plan, personal.plan, a.plan_tier) AS plan_tier,
       CASE WHEN seat.plan IS NOT NULL THEN 'team'
            WHEN personal.plan IS NOT NULL THEN 'personal' ELSE 'account' END AS source
FROM accounts a
LEFT JOIN account_user_links l ON l.account_id = a.id AND l.is_primary
LEFT JOIN LATERAL (
    SELECT CASE max(CASE r."roleId"
                WHEN 'sub_max' THEN 3 WHEN 'sub_business' THEN 2
                WHEN 'sub_opus' THEN 1 WHEN 'sub_sonnet' THEN 1 WHEN 'sub_haiku' THEN 1
                WHEN 'professional_subscriber' THEN 1 WHEN 'team_subscriber' THEN 1
                WHEN 'corporate' THEN 1 END)
           WHEN 3 THEN 'max' WHEN 2 THEN 'business' WHEN 1 THEN 'premium' END AS plan
    FROM "RolesOnUsers" r WHERE r."userId" = l.user_profile_id
) personal ON true
LEFT JOIN LATERAL (
    SELECT CASE WHEN count(*) = 1 THEN min(tu.plan::text) ELSE 'rox_pilot' END AS plan
    FROM team_user tu JOIN team t ON t.id = tu.team_id
    WHERE tu.user_id = l.user_profile_id
      AND (t.enterprise OR (t.paying AND t.subscription_id IS NOT NULL))
    HAVING count(*) > 0
) seat ON true;

-- The instant selects an override over the current subscription, not a
-- prediction of a future invoice. The right endpoint is always exclusive.
CREATE FUNCTION owner_effective_entitlement(subject uuid, instant timestamptz)
RETURNS TABLE (plan_tier text, subscribed boolean, source text, expires_at timestamptz,
               subscription_tier text, subscription_source text, assignment_id uuid)
LANGUAGE sql STABLE AS $$
    SELECT coalesce(m.plan_tier, s.plan_tier),
           coalesce(m.plan_tier, s.plan_tier) IN ('premium','business','max'),
           CASE WHEN m.assignment_id IS NOT NULL THEN 'manual' ELSE s.source END,
           least(m.ends_at, m.revoked_at), s.plan_tier, s.source, m.assignment_id
    FROM owner_subscription s
    LEFT JOIN owner_plan_assignments m ON m.account_id = s.account_id
        AND greatest(m.starts_at, m.created_at) <= instant AND instant < m.ends_at
        AND (m.revoked_at IS NULL OR instant < m.revoked_at)
    WHERE s.account_id = subject
$$;

-- The pending row is also the transactional mail queue. A resend changes the
-- delivery ID; an old worker can never complete a newer request. No signup
-- tokens or credentials are issued, even transiently, by the directory.
CREATE TABLE owner_invitations (
    invitation_id uuid PRIMARY KEY,
    command_id uuid UNIQUE NOT NULL,
    created_by uuid NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    email text NOT NULL CHECK (email = lower(btrim(email))),
    display_name text NOT NULL CHECK (char_length(display_name) BETWEEN 1 AND 120),
    team_id uuid,
    plan_tier text NOT NULL CHECK (plan_tier IN ('rox_pilot','premium','business','max')),
    ends_at timestamptz NOT NULL CHECK (ends_at > created_at),
    state text NOT NULL DEFAULT 'pending' CHECK (state IN ('pending','accepted','cancelled','expired','conflict')),
    account_id uuid,
    resolved_at timestamptz,
    delivery_id uuid UNIQUE NOT NULL,
    delivery_state text NOT NULL DEFAULT 'queued' CHECK (delivery_state IN ('queued','sending','sent','failed','unknown')),
    queued_at timestamptz NOT NULL DEFAULT now(),
    claimed_at timestamptz,
    sent_at timestamptz,
    CHECK ((state = 'pending') = (resolved_at IS NULL)),
    CHECK ((state = 'accepted') = (account_id IS NOT NULL))
);
CREATE UNIQUE INDEX owner_invitations_pending ON owner_invitations(email) WHERE state = 'pending';
CREATE INDEX owner_invitations_mail_queue ON owner_invitations(queued_at)
    WHERE state = 'pending' AND delivery_state IN ('queued','sending');

-- Keep evidence separate. A matching email/domain is a candidate, never
-- authority for inserting a profile link or for changing membership.
CREATE VIEW owner_directory_profiles AS
SELECT l.account_id, l.user_profile_id, l.rox_user_id, l.is_primary,
       u."organizationId" AS company_id, e."organizationId" AS email_company_id,
       d."organizationId" AS domain_company_id
FROM account_user_links l
LEFT JOIN "User" u ON u.id = l.user_profile_id
LEFT JOIN "OrganizationEmailMatches" e ON e.email = lower(btrim(u.email))
LEFT JOIN "OrganizationEmailMatches" d ON d.email = nullif(split_part(lower(btrim(u.email)), '@', 2), 'rox.one');

-- Record when the binding was observed, not a fabricated company assignment
-- going back to account creation. No FK into mutable identity rows.
CREATE TABLE owner_profile_history (
    version bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    account_id uuid NOT NULL,
    user_profile_id text NOT NULL,
    rox_user_id uuid,
    is_primary boolean NOT NULL,
    company_id integer,
    email_company_id integer,
    domain_company_id integer,
    valid_from timestamptz NOT NULL DEFAULT clock_timestamp(),
    valid_until timestamptz CHECK (valid_until >= valid_from)
);
CREATE UNIQUE INDEX owner_profile_current ON owner_profile_history(user_profile_id) WHERE valid_until IS NULL;
CREATE INDEX owner_profile_history_account ON owner_profile_history(account_id, valid_from DESC);
CREATE INDEX owner_profile_history_company ON owner_profile_history(company_id, valid_from DESC);
CREATE INDEX owner_profile_history_user ON owner_profile_history(user_profile_id, valid_from DESC);

CREATE FUNCTION owner_record_profile(profile text) RETURNS void LANGUAGE plpgsql AS $$
DECLARE
    observed owner_directory_profiles%ROWTYPE;
    changed_at timestamptz;
BEGIN
    -- A waiter must observe the directory after the previous recorder commits,
    -- including when the profile has no history row to lock yet.
    PERFORM pg_advisory_xact_lock(hashtextextended('owner-profile-history:' || profile, 0));
    SELECT * INTO observed FROM owner_directory_profiles WHERE user_profile_id = profile;
    changed_at := clock_timestamp();
    UPDATE owner_profile_history SET valid_until = changed_at
    WHERE user_profile_id = profile AND valid_until IS NULL
      AND ROW(account_id,rox_user_id,is_primary,company_id,email_company_id,domain_company_id)
          IS DISTINCT FROM ROW(observed.account_id,observed.rox_user_id,observed.is_primary,
                               observed.company_id,observed.email_company_id,observed.domain_company_id);
    IF observed.account_id IS NOT NULL THEN
        INSERT INTO owner_profile_history(account_id,user_profile_id,rox_user_id,is_primary,company_id,
                                          email_company_id,domain_company_id,valid_from)
        VALUES (observed.account_id,profile,observed.rox_user_id,observed.is_primary,observed.company_id,
                observed.email_company_id,observed.domain_company_id,changed_at)
        ON CONFLICT (user_profile_id) WHERE valid_until IS NULL DO NOTHING;
    END IF;
END $$;

CREATE FUNCTION owner_profile_changed() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
    prev_id text;
    next_id text;
BEGIN
    IF TG_TABLE_NAME = 'account_user_links' THEN
        prev_id := OLD.user_profile_id;
        next_id := NEW.user_profile_id;
    ELSIF TG_TABLE_NAME = 'User' THEN
        prev_id := OLD.id;
        next_id := NEW.id;
    ELSE
        PERFORM owner_record_profile(u.id)
        FROM "User" u JOIN account_user_links l ON l.user_profile_id = u.id
        WHERE lower(btrim(u.email)) IN (OLD.email, NEW.email)
           OR nullif(split_part(lower(btrim(u.email)), '@', 2), 'rox.one') IN (OLD.email, NEW.email)
        ORDER BY u.id;
        RETURN NULL;
    END IF;
    PERFORM owner_record_profile(id)
    FROM (SELECT prev_id AS id UNION SELECT next_id) profiles
    WHERE id IS NOT NULL ORDER BY id;
    RETURN NULL;
END $$;
CREATE TRIGGER owner_profile_link_changes AFTER INSERT OR UPDATE OR DELETE ON account_user_links
    FOR EACH ROW EXECUTE FUNCTION owner_profile_changed();
CREATE TRIGGER owner_profile_company_changes AFTER INSERT OR UPDATE OF id, email, "organizationId" OR DELETE ON "User"
    FOR EACH ROW EXECUTE FUNCTION owner_profile_changed();
CREATE TRIGGER owner_profile_rule_changes AFTER INSERT OR UPDATE OR DELETE ON "OrganizationEmailMatches"
    FOR EACH ROW EXECUTE FUNCTION owner_profile_changed();
INSERT INTO owner_profile_history(account_id,user_profile_id,rox_user_id,is_primary,company_id,
                                  email_company_id,domain_company_id)
SELECT account_id,user_profile_id,rox_user_id,is_primary,company_id,email_company_id,domain_company_id
FROM owner_directory_profiles;

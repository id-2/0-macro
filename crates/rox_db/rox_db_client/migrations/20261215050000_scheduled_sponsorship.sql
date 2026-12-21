SET LOCAL lock_timeout = '3s';

-- Immutable terms versions for paid scheduled/background routine sponsorship.
-- Every confirmation mints a new version bound to scope, payer, and membership generation.
CREATE SEQUENCE scheduled_sponsorship_terms_version;

CREATE TABLE scheduled_sponsorship_terms (
    terms_version BIGINT PRIMARY KEY DEFAULT nextval('scheduled_sponsorship_terms_version'),
    action_id UUID NOT NULL,
    configuration_revision BIGINT NOT NULL CHECK (configuration_revision >= 0),
    scope_digest TEXT NOT NULL,
    terms_digest TEXT NOT NULL,
    job_name TEXT NOT NULL,
    actions_snapshot JSONB NOT NULL CHECK (jsonb_typeof(actions_snapshot) = 'array'),
    trigger_snapshot JSONB NOT NULL CHECK (jsonb_typeof(trigger_snapshot) = 'object'),
    user_id TEXT NOT NULL,
    payer_account_id UUID,
    membership_generation BIGINT NOT NULL DEFAULT 0 CHECK (membership_generation >= 0),
    team_id UUID,
    term_starts_at TIMESTAMPTZ NOT NULL,
    term_ends_at TIMESTAMPTZ CHECK (term_ends_at IS NULL OR term_ends_at > term_starts_at),
    ceiling_micro_usd BIGINT NOT NULL CHECK (ceiling_micro_usd >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX scheduled_sponsorship_terms_action_idx
    ON scheduled_sponsorship_terms (action_id, terms_version DESC);

ALTER TABLE scheduled_sponsorship_terms
    ADD CONSTRAINT scheduled_sponsorship_terms_action_fkey
    FOREIGN KEY (action_id) REFERENCES scheduled_action (id) ON DELETE CASCADE NOT VALID;

CREATE FUNCTION prevent_scheduled_sponsorship_terms_update()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'scheduled_sponsorship_terms rows are immutable';
END;
$$;

CREATE TRIGGER scheduled_sponsorship_terms_immutable
    BEFORE UPDATE ON scheduled_sponsorship_terms
    FOR EACH ROW
    EXECUTE FUNCTION prevent_scheduled_sponsorship_terms_update();

-- Consent lifecycle bound to an immutable terms version, responsible payer, and membership generation.
CREATE TABLE scheduled_sponsorship_consents (
    action_id UUID NOT NULL,
    terms_version BIGINT NOT NULL REFERENCES scheduled_sponsorship_terms (terms_version) ON DELETE CASCADE,
    user_id TEXT NOT NULL,
    payer_account_id UUID,
    membership_generation BIGINT NOT NULL DEFAULT 0 CHECK (membership_generation >= 0),
    team_id UUID,
    status TEXT NOT NULL CHECK (status IN ('confirmed', 'paused', 'revoked', 'superseded')),
    pause_reason TEXT CHECK (
        pause_reason IS NULL OR pause_reason IN (
            'missing_consent',
            'scope_changed',
            'consent_revoked',
            'consent_expired',
            'membership_changed',
            'payer_unavailable',
            'ceiling_reached'
        )
    ),
    confirmed_by_user_id TEXT NOT NULL,
    confirmed_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    paused_at TIMESTAMPTZ,
    revoked_at TIMESTAMPTZ,
    revoked_by_user_id TEXT,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (action_id, terms_version),
    CHECK (status <> 'revoked' OR revoked_at IS NOT NULL),
    CHECK (status IN ('confirmed', 'superseded') OR pause_reason IS NOT NULL)
);

CREATE UNIQUE INDEX scheduled_sponsorship_consents_active_idx
    ON scheduled_sponsorship_consents (action_id)
    WHERE status = 'confirmed';

ALTER TABLE scheduled_sponsorship_consents
    ADD CONSTRAINT scheduled_sponsorship_consents_action_fkey
    FOREIGN KEY (action_id) REFERENCES scheduled_action (id) ON DELETE CASCADE NOT VALID;

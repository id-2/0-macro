SET LOCAL lock_timeout = '3s';

-- Owner reporting facts (PR7/U9; R46-R54, R65-R66, R28-R30).
--
-- Raw events are keyed by a caller-stable `event_id`, so a late or retried
-- delivery upserts the same row instead of double counting. Aggregates are
-- always recomputed over `occurred_at`, which moves the fact into the right
-- period when a delayed event arrives.
--
-- Erasure boundary (U8): rows carry the account's access generation at write
-- time plus `erased_at`. Before recording, and again when rebuilding a
-- report, writers must check `account_closure` / `account_erasure_receipt`
-- for the account's generation and drop the personal link (account, profile,
-- device) while keeping anonymized cost facts. Personal content (secrets,
-- codes, prompts, responses, email bodies, addresses) is never stored here;
-- only an application-side allowlist of property keys may be written.

-- Immutable raw fact log: funnel stages, sign-in attempts/refusals/logins,
-- session ends and confirmed activity signals.
CREATE TABLE IF NOT EXISTS owner_reporting_events (
    event_id TEXT PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN (
        'funnel.invite_sent',
        'funnel.signup_started',
        'funnel.email_confirmed',
        'funnel.passkey_registered',
        'funnel.activated',
        'funnel.key_confirmed',
        'funnel.first_useful_request',
        'signin.attempt',
        'signin.refused',
        'signin.success',
        'session.end',
        'activity.confirmed',
        'activity.api_call'
    )),
    -- Event time: every period aggregate is derived from this column, never
    -- from receipt time, so late delivery updates the affected periods.
    occurred_at TIMESTAMPTZ NOT NULL,
    received_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    account_id UUID REFERENCES accounts(id) ON DELETE RESTRICT,
    profile_id TEXT,
    device_id TEXT,
    -- Ingest source (application allowlist, e.g. passwordless_callback).
    source TEXT NOT NULL,
    -- Allowlisted scalar properties only; enforced application-side.
    properties JSONB NOT NULL DEFAULT '{}',
    erased_at TIMESTAMPTZ,
    generation BIGINT CHECK (generation IS NULL OR generation >= 0)
);

-- Time + account + kind covers funnel, sign-in and activity period queries.
CREATE INDEX IF NOT EXISTS owner_reporting_events_time_account_kind
    ON owner_reporting_events (occurred_at, account_id, kind);
CREATE INDEX IF NOT EXISTS owner_reporting_events_account_kind_time
    ON owner_reporting_events (account_id, kind, occurred_at);
CREATE INDEX IF NOT EXISTS owner_reporting_events_kind_time
    ON owner_reporting_events (kind, occurred_at);

-- Funnel progress: one row per (account, stage). Repeating a stage updates
-- `last_seen_at` / `event_count` but never creates a new registration.
CREATE TABLE IF NOT EXISTS owner_reporting_funnel (
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    stage TEXT NOT NULL CHECK (stage IN (
        'invite_sent',
        'signup_started',
        'email_confirmed',
        'passkey_registered',
        'activated',
        'key_confirmed',
        'first_useful_request'
    )),
    first_seen_at TIMESTAMPTZ NOT NULL,
    last_seen_at TIMESTAMPTZ NOT NULL,
    event_count BIGINT NOT NULL DEFAULT 1 CHECK (event_count >= 1),
    first_event_id TEXT,
    erased_at TIMESTAMPTZ,
    generation BIGINT CHECK (generation IS NULL OR generation >= 0),
    PRIMARY KEY (account_id, stage)
);

CREATE INDEX IF NOT EXISTS owner_reporting_funnel_stage_time
    ON owner_reporting_funnel (stage, first_seen_at);

-- Presence / activity signals tied to a verified session and device with
-- visible-app confirmation and source freshness. `event_id` is stable per
-- (account, device, minute bucket) so beacon replays collapse to one row.
-- `signal_kind = 'human'` counts toward DAU/WAU/MAU; `'api'` rows are
-- machine/API consumers shown separately and never counted as people.
CREATE TABLE IF NOT EXISTS owner_reporting_presence (
    event_id TEXT PRIMARY KEY,
    account_id UUID REFERENCES accounts(id) ON DELETE RESTRICT,
    device_id TEXT NOT NULL DEFAULT '',
    session_fp TEXT NOT NULL DEFAULT '',
    signal_kind TEXT NOT NULL DEFAULT 'human'
        CHECK (signal_kind IN ('human', 'api')),
    -- Confirmed visible-app activity time (human) or confirmed API call time.
    confirmed_at TIMESTAMPTZ NOT NULL,
    source TEXT NOT NULL,
    -- When the source last reported healthy; a stale source means "unknown",
    -- never "offline".
    source_seen_at TIMESTAMPTZ NOT NULL,
    erased_at TIMESTAMPTZ,
    generation BIGINT CHECK (generation IS NULL OR generation >= 0)
);

CREATE INDEX IF NOT EXISTS owner_reporting_presence_account_time
    ON owner_reporting_presence (account_id, confirmed_at);
CREATE INDEX IF NOT EXISTS owner_reporting_presence_source_time
    ON owner_reporting_presence (source, source_seen_at);
CREATE INDEX IF NOT EXISTS owner_reporting_presence_kind_time
    ON owner_reporting_presence (signal_kind, confirmed_at);

-- Source health: distinguishes "no signal, source healthy" (inactive) from
-- "source lost" (unknown). Updated best-effort alongside signal ingest.
CREATE TABLE IF NOT EXISTS owner_reporting_source_health (
    source TEXT PRIMARY KEY,
    last_seen_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_error_at TIMESTAMPTZ,
    note TEXT
);

-- Per-operation query facts (R53): one row per unique operation id. Tokens
-- are stored split (in / out / cached / reasoning) without double counting;
-- user charge and provider cost stay separate (R28-R30).
CREATE TABLE IF NOT EXISTS owner_reporting_query_log (
    id TEXT PRIMARY KEY,
    occurred_at TIMESTAMPTZ NOT NULL,
    received_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    executor_account_id UUID REFERENCES accounts(id) ON DELETE RESTRICT,
    payer_account_id UUID REFERENCES accounts(id) ON DELETE RESTRICT,
    payer_kind TEXT NOT NULL DEFAULT 'personal'
        CHECK (payer_kind IN ('personal', 'team_seat', 'external')),
    attempts INTEGER NOT NULL DEFAULT 1 CHECK (attempts >= 1),
    requested_model TEXT,
    actual_model TEXT,
    latency_ms BIGINT CHECK (latency_ms IS NULL OR latency_ms >= 0),
    result TEXT NOT NULL CHECK (result IN (
        'ok', 'error', 'refused_policy', 'refused_quota',
        'refused_provider', 'cancelled'
    )),
    rule TEXT,
    tokens_in BIGINT NOT NULL DEFAULT 0 CHECK (tokens_in >= 0),
    tokens_out BIGINT NOT NULL DEFAULT 0 CHECK (tokens_out >= 0),
    tokens_cached BIGINT NOT NULL DEFAULT 0 CHECK (tokens_cached >= 0),
    tokens_reasoning BIGINT NOT NULL DEFAULT 0 CHECK (tokens_reasoning >= 0),
    charged_micro_usd BIGINT CHECK (charged_micro_usd IS NULL OR charged_micro_usd >= 0),
    provider_cost_micro_usd BIGINT
        CHECK (provider_cost_micro_usd IS NULL OR provider_cost_micro_usd >= 0),
    currency TEXT NOT NULL DEFAULT 'USD',
    key_id TEXT,
    channel TEXT,
    provider TEXT,
    agent TEXT,
    -- Membership snapshot at event time (team only; company/space/group travel
    -- in `team_id`'s history row or in event properties, never re-derived).
    team_id UUID,
    properties JSONB NOT NULL DEFAULT '{}',
    erased_at TIMESTAMPTZ,
    generation BIGINT CHECK (generation IS NULL OR generation >= 0)
);

CREATE INDEX IF NOT EXISTS owner_reporting_query_log_time_account
    ON owner_reporting_query_log (occurred_at, executor_account_id);
CREATE INDEX IF NOT EXISTS owner_reporting_query_log_time_payer
    ON owner_reporting_query_log (occurred_at, payer_account_id);
CREATE INDEX IF NOT EXISTS owner_reporting_query_log_model_time
    ON owner_reporting_query_log (actual_model, occurred_at);
CREATE INDEX IF NOT EXISTS owner_reporting_query_log_team_time
    ON owner_reporting_query_log (team_id, occurred_at);

-- Audit of owner report exports and queries (R65): who ran what, over which
-- filters, with what result. Never stores secrets, prompts or content.
CREATE TABLE IF NOT EXISTS owner_reporting_export_audit (
    id UUID PRIMARY KEY,
    occurred_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    executor_account_id UUID REFERENCES accounts(id) ON DELETE RESTRICT,
    kind TEXT NOT NULL,
    filters JSONB NOT NULL DEFAULT '{}',
    format TEXT NOT NULL,
    row_count BIGINT NOT NULL DEFAULT 0 CHECK (row_count >= 0),
    masked_fields TEXT[] NOT NULL DEFAULT '{}',
    detail TEXT
);

CREATE INDEX IF NOT EXISTS owner_reporting_export_audit_time_executor
    ON owner_reporting_export_audit (occurred_at, executor_account_id);

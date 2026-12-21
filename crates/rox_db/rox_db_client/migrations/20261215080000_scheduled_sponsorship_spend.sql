SET LOCAL lock_timeout = '3s';

-- Per-terms spend ledger for scheduled sponsorship. The row is the single
-- source of truth for remaining ceiling: actual spend is maintained from
-- ai_usage by trigger, and holds are subtracted from the remaining budget.
CREATE TABLE scheduled_sponsorship_spend (
    action_id UUID NOT NULL,
    terms_version BIGINT NOT NULL,
    spent_micro_usd BIGINT NOT NULL DEFAULT 0 CHECK (spent_micro_usd >= 0),
    held_micro_usd BIGINT NOT NULL DEFAULT 0 CHECK (held_micro_usd >= 0),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (action_id, terms_version),
    FOREIGN KEY (action_id, terms_version)
        REFERENCES scheduled_sponsorship_consents (action_id, terms_version)
        ON DELETE CASCADE
);

-- One reservation per provider invocation. A replay with the same invocation
-- key reuses the existing row instead of reserving twice.
CREATE TABLE scheduled_sponsorship_holds (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    action_id UUID NOT NULL,
    terms_version BIGINT NOT NULL,
    invocation_id UUID NOT NULL UNIQUE,
    amount_micro_usd BIGINT NOT NULL CHECK (amount_micro_usd > 0),
    state TEXT NOT NULL CHECK (state IN ('held', 'settled', 'released', 'forfeited')),
    expires_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    settled_at TIMESTAMPTZ,
    usage_id UUID,
    FOREIGN KEY (action_id, terms_version)
        REFERENCES scheduled_sponsorship_spend (action_id, terms_version)
        ON DELETE CASCADE
);

CREATE INDEX scheduled_sponsorship_holds_expiry_idx
    ON scheduled_sponsorship_holds (expires_at)
    WHERE state = 'held';

-- A usage row may settle the exact hold that reserved it. Older writers leave
-- this null; a hold is settled by at most one usage row.
ALTER TABLE ai_usage
    ADD COLUMN sponsorship_hold_id UUID REFERENCES scheduled_sponsorship_holds (id) ON DELETE SET NULL;

CREATE UNIQUE INDEX ai_usage_sponsorship_hold_idx
    ON ai_usage (sponsorship_hold_id)
    WHERE sponsorship_hold_id IS NOT NULL;

CREATE FUNCTION scheduled_sponsorship_usage_micro_usd(u ai_usage)
RETURNS bigint
LANGUAGE sql
IMMUTABLE
AS $$
    SELECT CASE
        WHEN u IS NULL OR NOT u.count_usage OR u.agent_api_key_id IS NOT NULL THEN 0
        ELSE ROUND(COALESCE(
            u.total::numeric * 1000000,
            u.input_tokens::numeric * 5.0
                + u.output_tokens::numeric * 25.0
                + u.cache_read_input_tokens::numeric * 0.5
                + u.cache_write_input_tokens::numeric * 6.25
        ))::bigint
    END
$$;

-- Apply one usage row's cost to every current sponsored terms version it
-- belongs to, and settle any hold linked to the row. `sign` is +1 for an
-- inserted/new row and -1 for a deleted/old row.
CREATE FUNCTION scheduled_sponsorship_apply_usage(u ai_usage, sign integer)
RETURNS void
LANGUAGE plpgsql
AS $$
DECLARE
    cost bigint := scheduled_sponsorship_usage_micro_usd(u);
    hold_row scheduled_sponsorship_holds%ROWTYPE;
    ledger record;
    is_hold_ledger boolean;
BEGIN
    IF u IS NULL THEN
        RETURN;
    END IF;

    IF u.sponsorship_hold_id IS NOT NULL THEN
        SELECT * INTO hold_row
        FROM scheduled_sponsorship_holds
        WHERE id = u.sponsorship_hold_id
        FOR UPDATE;
    END IF;

    FOR ledger IN
        SELECT DISTINCT candidate.action_id, candidate.terms_version
        FROM (
            SELECT hold_row.action_id, hold_row.terms_version
            WHERE hold_row.id IS NOT NULL
            UNION ALL
            SELECT c.action_id, c.terms_version
            FROM scheduled_sponsorship_consents c
            JOIN scheduled_sponsorship_terms t
              ON t.action_id = c.action_id AND t.terms_version = c.terms_version
            WHERE hold_row.id IS NULL
              AND c.terms_version = (
                    SELECT MAX(c2.terms_version)
                    FROM scheduled_sponsorship_consents c2
                    WHERE c2.action_id = c.action_id
                )
              AND u.created_at >= t.term_starts_at
              AND (
                  u.routine_root_id = c.action_id
                  OR u.routine_id = c.action_id
                  OR EXISTS (
                      SELECT 1
                      FROM action_execution_record r
                      WHERE r.id = u.agent_session_id
                        AND r.action_id = c.action_id
                        AND r.start_time >= t.term_starts_at - interval '1 hour'
                  )
              )
        ) AS candidate
    LOOP
        is_hold_ledger := hold_row.id IS NOT NULL
            AND ledger.action_id = hold_row.action_id
            AND ledger.terms_version = hold_row.terms_version;

        IF sign > 0 THEN
            UPDATE scheduled_sponsorship_spend
            SET spent_micro_usd = spent_micro_usd + cost,
                updated_at = now()
            WHERE action_id = ledger.action_id
              AND terms_version = ledger.terms_version;

            IF is_hold_ledger AND hold_row.state IN ('held', 'forfeited') THEN
                IF hold_row.state = 'held' THEN
                    UPDATE scheduled_sponsorship_spend
                    SET held_micro_usd = GREATEST(held_micro_usd - hold_row.amount_micro_usd, 0),
                        updated_at = now()
                    WHERE action_id = ledger.action_id
                      AND terms_version = ledger.terms_version;
                ELSE
                    -- The expiry sweep already charged the hold amount as
                    -- spend. Replace it with the actual cost once.
                    UPDATE scheduled_sponsorship_spend
                    SET spent_micro_usd = GREATEST(spent_micro_usd - hold_row.amount_micro_usd, 0),
                        updated_at = now()
                    WHERE action_id = ledger.action_id
                      AND terms_version = ledger.terms_version;
                END IF;

                UPDATE scheduled_sponsorship_holds
                SET state = 'settled',
                    settled_at = now(),
                    usage_id = u.id
                WHERE id = hold_row.id;

                hold_row.state := 'settled';
            END IF;
        ELSE
            UPDATE scheduled_sponsorship_spend
            SET spent_micro_usd = GREATEST(spent_micro_usd - cost, 0),
                updated_at = now()
            WHERE action_id = ledger.action_id
              AND terms_version = ledger.terms_version;
        END IF;
    END LOOP;
END
$$;

CREATE FUNCTION scheduled_sponsorship_ai_usage_changed()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF TG_OP = 'INSERT' THEN
        PERFORM scheduled_sponsorship_apply_usage(NEW, 1);
    ELSIF TG_OP = 'DELETE' THEN
        PERFORM scheduled_sponsorship_apply_usage(OLD, -1);
    ELSE
        PERFORM scheduled_sponsorship_apply_usage(OLD, -1);
        PERFORM scheduled_sponsorship_apply_usage(NEW, 1);
    END IF;
    RETURN NULL;
END
$$;

CREATE TRIGGER scheduled_sponsorship_ai_usage_ledger
    AFTER INSERT OR UPDATE OR DELETE ON ai_usage
    FOR EACH ROW
    EXECUTE FUNCTION scheduled_sponsorship_ai_usage_changed();

-- Backfill active confirmed terms once using the same predicate and fallback
-- prices as the removed per-read SUM. Rounding matches the old resolver's
-- truncation into micro-USD; terms with no spend start at zero.
INSERT INTO scheduled_sponsorship_spend (
    action_id,
    terms_version,
    spent_micro_usd,
    held_micro_usd
)
SELECT
    c.action_id,
    c.terms_version,
    COALESCE((
        SELECT trunc((
            COALESCE(SUM(COALESCE(
                u.total::float8,
                u.input_tokens::float8 / 1000000.0 * 5.0
                    + u.output_tokens::float8 / 1000000.0 * 25.0
                    + u.cache_read_input_tokens::float8 / 1000000.0 * 0.5
                    + u.cache_write_input_tokens::float8 / 1000000.0 * 6.25
            )), 0.0) * 1000000.0
        )::numeric)::bigint
        FROM ai_usage u
        WHERE u.created_at >= t.term_starts_at
          AND u.agent_api_key_id IS NULL
          AND u.count_usage
          AND (
              u.routine_root_id = c.action_id
              OR u.routine_id = c.action_id
              OR u.agent_session_id IN (
                  SELECT r.id
                  FROM action_execution_record r
                  WHERE r.action_id = c.action_id
                    AND r.start_time >= t.term_starts_at - interval '1 hour'
              )
          )
    ), 0),
    0
FROM scheduled_sponsorship_consents c
JOIN scheduled_sponsorship_terms t
  ON t.action_id = c.action_id AND t.terms_version = c.terms_version
WHERE c.status = 'confirmed'
ON CONFLICT (action_id, terms_version) DO NOTHING;

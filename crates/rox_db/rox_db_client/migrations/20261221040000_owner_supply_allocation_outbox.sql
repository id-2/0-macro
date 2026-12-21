SET LOCAL lock_timeout = '3s';

-- Keep the version even after acknowledgment. An old in-flight delivery must
-- never win over a newer update, including deletes and delete/recreate cycles.
CREATE TABLE owner_supply_allocation_outbox (
    account_id uuid NOT NULL,
    pool_id text NOT NULL,
    version bigint NOT NULL DEFAULT 1 CHECK (version BETWEEN 1 AND 9007199254740991),
    payload jsonb,
    entitlement_tier text,
    refresh_at timestamptz,
    next_attempt_at timestamptz DEFAULT now(),
    lease uuid,
    attempts integer NOT NULL DEFAULT 0,
    PRIMARY KEY (account_id, pool_id)
);
CREATE INDEX owner_supply_allocation_due ON owner_supply_allocation_outbox
    (next_attempt_at, account_id, pool_id) WHERE next_attempt_at IS NOT NULL;
CREATE INDEX owner_supply_allocation_refresh ON owner_supply_allocation_outbox
    (refresh_at, account_id, pool_id) WHERE refresh_at IS NOT NULL;

CREATE FUNCTION owner_supply_queue_allocations(subjects uuid[], pools text[])
RETURNS void LANGUAGE sql AS $$
    INSERT INTO owner_supply_allocation_outbox AS q (account_id, pool_id)
    SELECT DISTINCT account_id, pool_id
    FROM unnest(subjects, pools) AS keys(account_id, pool_id)
    ORDER BY account_id, pool_id
    ON CONFLICT (account_id, pool_id) DO UPDATE SET
        version = q.version + 1, payload = NULL, refresh_at = NULL,
        next_attempt_at = statement_timestamp(), lease = NULL, attempts = 0;
$$;

CREATE FUNCTION owner_supply_capture_allocation() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'UPDATE' THEN
        PERFORM owner_supply_queue_allocations(
            ARRAY[OLD.account_id, NEW.account_id], ARRAY[OLD.pool_id, NEW.pool_id]);
    ELSIF TG_OP = 'DELETE' THEN
        PERFORM owner_supply_queue_allocations(ARRAY[OLD.account_id], ARRAY[OLD.pool_id]);
    ELSE
        PERFORM owner_supply_queue_allocations(ARRAY[NEW.account_id], ARRAY[NEW.pool_id]);
    END IF;
    RETURN NULL;
END;
$$;

CREATE TRIGGER owner_supply_capture_allocation_write
    AFTER INSERT OR DELETE OR UPDATE OF account_id, pool_id, mode, limit_amount, share_pct, ai_paused
    ON owner_account_pool_allocations FOR EACH ROW EXECUTE FUNCTION owner_supply_capture_allocation();
CREATE TRIGGER owner_supply_capture_boost_write
    AFTER INSERT OR DELETE OR UPDATE OF account_id, pool_id, boost_id, extra_amount, expires_at
    ON owner_account_quota_boosts FOR EACH ROW EXECUTE FUNCTION owner_supply_capture_allocation();

-- The row-level preset trigger sees both keys if a preset moves. Fan out to
-- effective tier members, including accounts without individual overrides.
CREATE FUNCTION owner_supply_capture_preset() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
    old_tier text;
    old_pool text;
    new_tier text;
    new_pool text;
BEGIN
    IF TG_OP <> 'INSERT' THEN
        old_tier := OLD.tier;
        old_pool := OLD.pool_id;
    END IF;
    IF TG_OP <> 'DELETE' THEN
        new_tier := NEW.tier;
        new_pool := NEW.pool_id;
    END IF;

    INSERT INTO owner_supply_allocation_outbox AS q (account_id, pool_id)
    SELECT DISTINCT a.id, p.pool_id
    FROM accounts a
    CROSS JOIN LATERAL owner_effective_entitlement(a.id, statement_timestamp()) e
    JOIN (VALUES (old_tier, old_pool), (new_tier, new_pool)) p(tier, pool_id)
        ON p.tier = e.plan_tier
    ORDER BY a.id, p.pool_id
    ON CONFLICT (account_id, pool_id) DO UPDATE SET
        version = q.version + 1, payload = NULL, refresh_at = NULL,
        next_attempt_at = statement_timestamp(), lease = NULL, attempts = 0;
    RETURN NULL;
END;
$$;

CREATE TRIGGER owner_supply_capture_preset_write
    AFTER INSERT OR DELETE OR UPDATE OF tier, pool_id, limit_amount, allow_free_fallback
    ON owner_pool_allocation_presets FOR EACH ROW EXECUTE FUNCTION owner_supply_capture_preset();

-- Macro's USD fields are dollars; Core's USD counters are integer micro-USD.
-- Convert through decimal arithmetic and omit unrepresentable grants.
CREATE FUNCTION owner_supply_runtime_amount(amount float8, unit text)
RETURNS jsonb LANGUAGE sql IMMUTABLE AS $$
    SELECT CASE
        WHEN amount < 0 OR amount >= 'Infinity'::float8 THEN NULL
        WHEN unit = 'usd' THEN (
            SELECT to_jsonb(micro::bigint)
            FROM (SELECT round(amount::numeric * 1000000) AS micro) converted
            WHERE micro <= 9007199254740991
        )
        ELSE to_jsonb(amount)
    END;
$$;

-- Only these admission fields can cross the service boundary. Expiration stays
-- in the immutable snapshot so Core can ignore a boost even after a lost reply.
CREATE FUNCTION owner_supply_allocation_payload(subject uuid, pool text, revision bigint, tier text)
RETURNS jsonb LANGUAGE sql STABLE AS $$
    SELECT jsonb_strip_nulls(jsonb_build_object(
        'accountId', subject,
        'poolId', pool,
        'version', revision,
        'mode', effective.mode,
        'limitAmount', CASE WHEN effective.mode = 'blocked' THEN '0'::jsonb ELSE quota.amount END,
        'sharePct', CASE WHEN effective.mode = 'percent_of_pool' THEN a.share_pct END,
        'aiPaused', coalesce(a.ai_paused, false),
        'allowFreeFallback', coalesce(p.allow_free_fallback, false),
        'boosts', coalesce((
            SELECT jsonb_agg(jsonb_build_object(
                'boostId', b.boost_id, 'extraAmount', extra.amount, 'expiresAt', b.expires_at
            ) ORDER BY b.boost_id)
            FROM owner_account_quota_boosts b
            CROSS JOIN LATERAL (SELECT owner_supply_runtime_amount(b.extra_amount, cp.unit) AS amount) extra
            WHERE b.account_id = subject AND b.pool_id = pool
                AND b.expires_at > statement_timestamp() AND isfinite(b.expires_at)
                AND extra.amount <> '0'::jsonb
        ), '[]'::jsonb)
    ))
    FROM (VALUES (subject, pool)) k(account_id, pool_id)
    LEFT JOIN owner_capacity_pools cp USING (pool_id)
    LEFT JOIN owner_account_pool_allocations a USING (account_id, pool_id)
    LEFT JOIN owner_pool_allocation_presets p ON p.pool_id = k.pool_id AND p.tier = $4
    CROSS JOIN LATERAL (
        SELECT owner_supply_runtime_amount(
            CASE WHEN a.mode IS NULL OR a.mode = 'inherit_preset' THEN p.limit_amount
                 ELSE a.limit_amount END, cp.unit
        ) AS amount
    ) quota
    CROSS JOIN LATERAL (SELECT
        CASE
            WHEN quota.amount IS NULL THEN 'blocked'
            WHEN a.mode = 'percent_of_pool' AND a.share_pct IS NULL THEN 'blocked'
            ELSE coalesce(nullif(a.mode, 'inherit_preset'), 'pooled_cap')
        END AS mode
    ) effective;
$$;

-- Existing active grants and preset members need their first version too.
INSERT INTO owner_supply_allocation_outbox (account_id, pool_id)
SELECT account_id, pool_id FROM owner_account_pool_allocations
UNION
SELECT account_id, pool_id FROM owner_account_quota_boosts WHERE expires_at > statement_timestamp()
UNION
SELECT a.id, p.pool_id
FROM owner_pool_allocation_presets p
CROSS JOIN accounts a
CROSS JOIN LATERAL owner_effective_entitlement(a.id, statement_timestamp()) e
WHERE e.plan_tier = p.tier;

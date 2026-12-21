SET LOCAL lock_timeout = '3s';

-- NULL leaves an existing or new source as a catalog draft. The binding names
-- an already provisioned gateway connection; it never contains credentials.
ALTER TABLE owner_upstream_sources
    ADD COLUMN route_provider text CHECK (
        route_provider COLLATE "C" ~ '^[A-Za-z0-9][A-Za-z0-9_.-]{0,127}$'
    ),
    ADD COLUMN max_request_micro_usd bigint CHECK (
        max_request_micro_usd BETWEEN 1 AND 9007199254740991
    ),
    ADD COLUMN zero_provider_tariff boolean NOT NULL DEFAULT false;

CREATE TABLE owner_supply_config_sync (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    version bigint NOT NULL DEFAULT 1 CHECK (version BETWEEN 1 AND 9007199254740991),
    acknowledged_version bigint NOT NULL DEFAULT 0 CHECK (acknowledged_version BETWEEN 0 AND version),
    next_attempt_at timestamptz DEFAULT statement_timestamp(),
    lease uuid,
    attempts integer NOT NULL DEFAULT 0
);
INSERT INTO owner_supply_config_sync DEFAULT VALUES;

CREATE FUNCTION owner_supply_config_changed() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    UPDATE owner_supply_config_sync
    SET version = version + 1, next_attempt_at = statement_timestamp(),
        lease = NULL, attempts = 0
    WHERE singleton;
    RETURN NULL;
END;
$$;

CREATE TRIGGER owner_supply_config_pool_membership
    AFTER INSERT OR DELETE ON owner_capacity_pools
    FOR EACH ROW EXECUTE FUNCTION owner_supply_config_changed();

CREATE TRIGGER owner_supply_config_pool_update
    AFTER UPDATE ON owner_capacity_pools
    FOR EACH ROW WHEN (
        ROW(OLD.pool_id, OLD.name, OLD.pool_role, OLD.pool_kind, OLD.unit, OLD.window_kind,
            OLD.routing_strategy, OLD.target_overcommit_pct, OLD.safe_buffer_pct,
            OLD.fallback_pool_id, OLD.fallback_on_user_quota, OLD.fallback_on_pool_exhausted,
            OLD.fallback_on_429, OLD.soft_rpm_per_user, OLD.enabled)
        IS DISTINCT FROM
        ROW(NEW.pool_id, NEW.name, NEW.pool_role, NEW.pool_kind, NEW.unit, NEW.window_kind,
            NEW.routing_strategy, NEW.target_overcommit_pct, NEW.safe_buffer_pct,
            NEW.fallback_pool_id, NEW.fallback_on_user_quota, NEW.fallback_on_pool_exhausted,
            NEW.fallback_on_429, NEW.soft_rpm_per_user, NEW.enabled)
    ) EXECUTE FUNCTION owner_supply_config_changed();

CREATE TRIGGER owner_supply_config_source_insert
    AFTER INSERT ON owner_upstream_sources
    FOR EACH ROW WHEN (NEW.route_provider IS NOT NULL)
    EXECUTE FUNCTION owner_supply_config_changed();

CREATE TRIGGER owner_supply_config_source_delete
    AFTER DELETE ON owner_upstream_sources
    FOR EACH ROW WHEN (OLD.route_provider IS NOT NULL)
    EXECUTE FUNCTION owner_supply_config_changed();

-- Only the operator's pause is policy. Runtime health, usage and cooldowns do
-- not get published; Core keeps its own counters and upstream cooldowns.
CREATE TRIGGER owner_supply_config_source_update
    AFTER UPDATE ON owner_upstream_sources
    FOR EACH ROW WHEN (
        (OLD.route_provider IS NOT NULL OR NEW.route_provider IS NOT NULL)
        AND ROW(OLD.source_id, OLD.pool_id, OLD.provider, OLD.source_kind, OLD.display_name,
                OLD.models_json, OLD.hard_cap_amount, OLD.hard_cap_rpm, OLD.max_concurrency,
                OLD.priority, OLD.route_provider, OLD.status = 'paused',
                OLD.zero_provider_tariff, OLD.max_request_micro_usd)
            IS DISTINCT FROM
            ROW(NEW.source_id, NEW.pool_id, NEW.provider, NEW.source_kind, NEW.display_name,
                NEW.models_json, NEW.hard_cap_amount, NEW.hard_cap_rpm, NEW.max_concurrency,
                NEW.priority, NEW.route_provider, NEW.status = 'paused',
                NEW.zero_provider_tariff, NEW.max_request_micro_usd)
    ) EXECUTE FUNCTION owner_supply_config_changed();

CREATE FUNCTION owner_supply_config_payload(revision bigint) RETURNS jsonb LANGUAGE sql STABLE AS $$
    SELECT jsonb_build_object(
        'version', revision,
        'pools', coalesce((
            SELECT jsonb_agg(jsonb_build_object(
                'poolId', p.pool_id,
                'name', p.name,
                'poolRole', p.pool_role,
                'poolKind', p.pool_kind,
                'unit', p.unit,
                'windowKind', p.window_kind,
                'routingStrategy', p.routing_strategy,
                'targetOvercommitPct', p.target_overcommit_pct,
                'safeBufferPct', p.safe_buffer_pct,
                'fallbackPoolId', p.fallback_pool_id,
                'fallbackOnUserQuota', p.fallback_on_user_quota,
                'fallbackOnPoolExhausted', p.fallback_on_pool_exhausted,
                'fallbackOn429', p.fallback_on_429,
                'softRpmPerUser', p.soft_rpm_per_user,
                'enabled', p.enabled
            ) ORDER BY p.pool_id)
            FROM owner_capacity_pools p
        ), '[]'::jsonb),
        'sources', coalesce((
            SELECT jsonb_agg(jsonb_build_object(
                'sourceId', s.source_id,
                'poolId', s.pool_id,
                'provider', s.provider,
                'sourceKind', s.source_kind,
                'displayName', s.display_name,
                'models', s.models_json,
                'hardCapAmount', owner_supply_runtime_amount(s.hard_cap_amount, p.unit),
                'hardCapRpm', s.hard_cap_rpm,
                'maxConcurrency', s.max_concurrency,
                'priority', s.priority,
                'routeProvider', s.route_provider,
                'paused', s.status = 'paused',
                'zeroProviderTariff', s.zero_provider_tariff,
                'maxRequestMicroUsd', CASE WHEN p.unit = 'usd' THEN s.max_request_micro_usd END
            ) ORDER BY s.source_id)
            FROM owner_upstream_sources s
            JOIN owner_capacity_pools p ON p.pool_id = s.pool_id
            WHERE s.route_provider IS NOT NULL
        ), '[]'::jsonb)
    );
$$;

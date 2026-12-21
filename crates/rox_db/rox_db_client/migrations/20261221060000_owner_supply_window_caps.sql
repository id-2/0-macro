SET LOCAL lock_timeout = '3s';

-- Independent rolling hard ceilings for USD API sources, stored in whole
-- micro-dollar precision. NULL means no ceiling for that window; the source's
-- existing hard cap and per-request maximum keep applying either way.
ALTER TABLE owner_upstream_sources
    ADD COLUMN daily_cap_usd numeric(16, 6) CHECK (
        daily_cap_usd >= 0.000001 AND daily_cap_usd <= 9007199254.740991
    ),
    ADD COLUMN monthly_cap_usd numeric(16, 6) CHECK (
        monthly_cap_usd >= 0.000001 AND monthly_cap_usd <= 9007199254.740991
    );

DROP TRIGGER owner_supply_config_source_update ON owner_upstream_sources;
CREATE TRIGGER owner_supply_config_source_update
    AFTER UPDATE ON owner_upstream_sources
    FOR EACH ROW WHEN (
        (OLD.route_provider IS NOT NULL OR NEW.route_provider IS NOT NULL)
        AND ROW(OLD.source_id, OLD.pool_id, OLD.provider, OLD.source_kind, OLD.display_name,
                OLD.models_json, OLD.hard_cap_amount, OLD.hard_cap_rpm, OLD.max_concurrency,
                OLD.priority, OLD.route_provider, OLD.status = 'paused',
                OLD.zero_provider_tariff, OLD.max_request_micro_usd,
                OLD.daily_cap_usd, OLD.monthly_cap_usd)
            IS DISTINCT FROM
            ROW(NEW.source_id, NEW.pool_id, NEW.provider, NEW.source_kind, NEW.display_name,
                NEW.models_json, NEW.hard_cap_amount, NEW.hard_cap_rpm, NEW.max_concurrency,
                NEW.priority, NEW.route_provider, NEW.status = 'paused',
                NEW.zero_provider_tariff, NEW.max_request_micro_usd,
                NEW.daily_cap_usd, NEW.monthly_cap_usd)
    ) EXECUTE FUNCTION owner_supply_config_changed();

-- Both keys are always present: an integer is a ceiling in micro-USD, null is
-- none. The column checks keep every value a JavaScript safe integer.
CREATE OR REPLACE FUNCTION owner_supply_config_payload(revision bigint) RETURNS jsonb LANGUAGE sql STABLE AS $$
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
                'maxRequestMicroUsd', CASE WHEN p.unit = 'usd' THEN s.max_request_micro_usd END,
                'dailyCapMicroUsd',
                    CASE WHEN p.unit = 'usd' THEN (s.daily_cap_usd * 1000000)::bigint END,
                'monthlyCapMicroUsd',
                    CASE WHEN p.unit = 'usd' THEN (s.monthly_cap_usd * 1000000)::bigint END
            ) ORDER BY s.source_id)
            FROM owner_upstream_sources s
            JOIN owner_capacity_pools p ON p.pool_id = s.pool_id
            WHERE s.route_provider IS NOT NULL
        ), '[]'::jsonb)
    );
$$;

-- Republish once so Core receives the new keys (as null) without waiting for
-- an unrelated policy edit.
UPDATE owner_supply_config_sync
SET version = version + 1, next_attempt_at = statement_timestamp(), lease = NULL, attempts = 0
WHERE singleton;

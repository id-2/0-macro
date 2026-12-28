SET LOCAL lock_timeout = '3s';

-- Look up the consents of the routines a usage row names instead of testing
-- every consent against the row. The trigger runs for every `ai_usage` row,
-- most of which belong to no routine, so its cost must not grow with the
-- number of sponsored routines. What is charged does not change.
CREATE OR REPLACE FUNCTION scheduled_sponsorship_apply_usage(u ai_usage, sign integer)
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
            SELECT latest.action_id, latest.terms_version
            FROM (
                SELECT u.routine_root_id AS action_id, NULL::timestamptz AS run_started_at
                UNION ALL
                SELECT u.routine_id, NULL::timestamptz
                UNION ALL
                SELECT r.action_id, r.start_time
                FROM action_execution_record r
                WHERE r.id = u.agent_session_id
            ) routine
            CROSS JOIN LATERAL (
                SELECT c.action_id, c.terms_version
                FROM scheduled_sponsorship_consents c
                WHERE c.action_id = routine.action_id
                ORDER BY c.terms_version DESC
                LIMIT 1
            ) latest
            JOIN scheduled_sponsorship_terms t
              ON t.action_id = latest.action_id
             AND t.terms_version = latest.terms_version
            WHERE hold_row.id IS NULL
              AND u.created_at >= t.term_starts_at
              AND (
                  routine.run_started_at IS NULL
                  OR routine.run_started_at >= t.term_starts_at - interval '1 hour'
              )
        ) AS candidate
        ORDER BY candidate.action_id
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

            -- Actual cost or a price recalculation above the authorized hold is
            -- a ceiling violation: pause the schedule and disable new runs.
            IF is_hold_ledger AND cost > hold_row.amount_micro_usd THEN
                UPDATE scheduled_sponsorship_consents
                SET status = 'paused',
                    pause_reason = 'ceiling_reached',
                    paused_at = COALESCE(paused_at, now()),
                    updated_at = now()
                WHERE action_id = ledger.action_id
                  AND terms_version = ledger.terms_version
                  AND status IN ('confirmed', 'paused');
                UPDATE scheduled_action
                SET enabled = false
                WHERE id = ledger.action_id;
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

-- Bind the routines that already run a personal bot to it. They keep running:
-- no reason is added. A task is either one agent task, or a program of steps;
-- a program with a code step, or with sub-routines, belongs to no bot. Routines
-- the running release saves after this are bound by the agent harness service
-- (`PgBotRoutines::bind_unbound`).
SET LOCAL lock_timeout = '5s';

-- A routine being saved or claimed now is left to that service too: waiting for
-- one while holding others could deadlock.
WITH asks AS (
    SELECT routine.id, bot.id AS bot_id
    FROM scheduled_action AS routine
    JOIN bots AS bot
        ON bot.personal
        AND bot.deleted_at IS NULL
        AND bot.owner_user_id = routine.owner
        AND bot.id::TEXT = lower(CASE
          WHEN routine.task -> 'steps' IS NULL
              THEN routine.task #>> '{agent,bot_id}'
          WHEN jsonb_typeof(routine.task -> 'steps') = 'array'
              AND routine.task -> 'steps' -> 1 IS NULL
              AND routine.task -> 'sub_routines' -> 0 IS NULL
              AND routine.task #>> '{steps,0,type}' = 'agent'
              THEN routine.task #>> '{steps,0,agent,bot_id}'
      END)
    WHERE routine.bot_id IS NULL
    FOR UPDATE OF routine SKIP LOCKED
)
UPDATE scheduled_action AS routine
SET bot_id = asks.bot_id
FROM asks
WHERE routine.id = asks.id;

ALTER TABLE scheduled_action
    VALIDATE CONSTRAINT scheduled_action_bot_priority_valid;
ALTER TABLE scheduled_action
    VALIDATE CONSTRAINT scheduled_action_block_reasons_valid;

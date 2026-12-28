-- Existing routines acquire a binding on first read or before replacement.
-- No changes to scheduled_action rows or to the program JSON.
SET LOCAL lock_timeout = '2s';

CREATE TABLE scheduled_action_flow (
    schedule_id uuid NOT NULL REFERENCES scheduled_action(id) ON DELETE CASCADE,
    revision bigint NOT NULL CHECK (revision > 0),
    layout_revision bigint NOT NULL DEFAULT 0 CHECK (layout_revision >= 0),
    positions jsonb NOT NULL DEFAULT '[]'::jsonb
        CHECK (jsonb_typeof(positions) = 'array' AND jsonb_array_length(positions) <= 40),
    PRIMARY KEY (schedule_id, revision)
);

-- Only top-level steps, bounded by routine_program::limits::MAX_STEPS.
-- Keep the kind but never copy executable steps or user prompts to history.
CREATE TABLE scheduled_action_flow_node (
    schedule_id uuid NOT NULL,
    revision bigint NOT NULL,
    step_index smallint NOT NULL CHECK (step_index BETWEEN 0 AND 39),
    node_id uuid NOT NULL,
    kind text NOT NULL CHECK (kind IN ('code', 'agent')),
    PRIMARY KEY (schedule_id, revision, step_index),
    UNIQUE (schedule_id, revision, node_id),
    FOREIGN KEY (schedule_id, revision) REFERENCES scheduled_action_flow(schedule_id, revision)
        ON DELETE CASCADE
);

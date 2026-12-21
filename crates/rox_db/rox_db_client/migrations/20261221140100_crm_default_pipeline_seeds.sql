SET LOCAL lock_timeout = '5s';
SET LOCAL statement_timeout = '30s';

-- One row per team whose default "Deals" CRM pipeline is settled: seeded once,
-- or not needed because the team already had pipelines. A settled team is
-- never seeded again, even after it deletes every pipeline.
CREATE TABLE IF NOT EXISTS crm_default_pipeline_seeds (
    team_id    UUID        PRIMARY KEY REFERENCES team (id) ON DELETE CASCADE,
    settled_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Teams that already have pipelines chose their own.
INSERT INTO crm_default_pipeline_seeds (team_id)
SELECT DISTINCT pipeline.team_id
FROM crm_pipeline_entities pipeline
JOIN team ON team.id = pipeline.team_id
ON CONFLICT (team_id) DO NOTHING;

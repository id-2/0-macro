-- The foreign keys to "User" and team briefly lock them against writes; give
-- up instead of queueing in front of others.
SET LOCAL lock_timeout = '5s';

-- Which widgets Home shows, in order: a person's own layout, a team's default,
-- or, with neither owner, the installation's default. The app validates and
-- bounds widgets.
CREATE TABLE home_layout (
    user_id TEXT REFERENCES "User"(id) ON DELETE CASCADE,
    team_id UUID REFERENCES team(id) ON DELETE CASCADE,
    widgets JSONB NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (num_nonnulls(user_id, team_id) <= 1)
);
-- One layout per owner, and one installation default.
CREATE UNIQUE INDEX home_layout_user ON home_layout(user_id) WHERE user_id IS NOT NULL;
CREATE UNIQUE INDEX home_layout_team ON home_layout(team_id) WHERE team_id IS NOT NULL;
CREATE UNIQUE INDEX home_layout_global ON home_layout((true))
    WHERE user_id IS NULL AND team_id IS NULL;

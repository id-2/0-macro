-- Someone who belongs to no workspace gets a support channel of their own.
-- The table is new in the same release and still empty.
SET LOCAL lock_timeout = '5s';

ALTER TABLE support_channel
    DROP CONSTRAINT support_channel_pkey,
    ALTER COLUMN team_id DROP NOT NULL,
    ADD COLUMN user_id TEXT REFERENCES "User" (id) ON UPDATE CASCADE ON DELETE CASCADE,
    ADD CONSTRAINT support_channel_team_id_key UNIQUE (team_id),
    ADD CONSTRAINT support_channel_user_id_key UNIQUE (user_id),
    ADD CONSTRAINT support_channel_one_owner CHECK (num_nonnulls(team_id, user_id) = 1);

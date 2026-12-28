-- A team that reads Russian, a member who chose English, one who chose nothing,
-- and a user with neither a language nor a team.
INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES
    ('00000000-0000-0000-0000-0000000000b1', 'own', 'own@test.com', 'cus_own'),
    ('00000000-0000-0000-0000-0000000000b2', 'team', 'team@test.com', 'cus_team'),
    ('00000000-0000-0000-0000-0000000000b3', 'neither', 'neither@test.com', 'cus_neither');

INSERT INTO "User" (id, email, rox_user_id, language) VALUES
    ('macro|own@test.com', 'own@test.com', '00000000-0000-0000-0000-0000000000b1', 'en'),
    ('macro|team@test.com', 'team@test.com', '00000000-0000-0000-0000-0000000000b2', NULL),
    ('macro|neither@test.com', 'neither@test.com', '00000000-0000-0000-0000-0000000000b3', NULL);

INSERT INTO team (id, name, owner_id, language) VALUES
    ('00000000-0000-0000-0000-0000000000a1', 'Team', 'macro|own@test.com', 'ru');

INSERT INTO team_user (user_id, team_id, team_role) VALUES
    ('macro|own@test.com', '00000000-0000-0000-0000-0000000000a1', 'owner'),
    ('macro|team@test.com', '00000000-0000-0000-0000-0000000000a1', 'member')
ON CONFLICT DO NOTHING;

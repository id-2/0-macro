INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES
    ('dddddddd-dddd-dddd-dddd-ddddddddddd1'::uuid, 'seen', 'seen@test.com', 'cus_seen'),
    ('dddddddd-dddd-dddd-dddd-ddddddddddd2'::uuid, 'never', 'never@test.com', 'cus_never'),
    ('dddddddd-dddd-dddd-dddd-ddddddddddd3'::uuid, 'agent', 'agent@test.com', 'cus_agent'),
    ('dddddddd-dddd-dddd-dddd-ddddddddddd4'::uuid, 'closed', 'closed@test.com', 'cus_closed'),
    ('dddddddd-dddd-dddd-dddd-ddddddddddd5'::uuid, 'other', 'other@test.com', 'cus_other');

INSERT INTO "User" (id, email, rox_user_id, "isAgent", "deactivatedAt") VALUES
    ('macro|seen@test.com', 'seen@test.com', 'dddddddd-dddd-dddd-dddd-ddddddddddd1'::uuid, FALSE, NULL),
    ('macro|never@test.com', 'never@test.com', 'dddddddd-dddd-dddd-dddd-ddddddddddd2'::uuid, FALSE, NULL),
    ('macro|agent@test.com', 'agent@test.com', 'dddddddd-dddd-dddd-dddd-ddddddddddd3'::uuid, TRUE, NULL),
    ('macro|closed@test.com', 'closed@test.com', 'dddddddd-dddd-dddd-dddd-ddddddddddd4'::uuid, FALSE, now()),
    ('macro|other@test.com', 'other@test.com', 'dddddddd-dddd-dddd-dddd-ddddddddddd5'::uuid, FALSE, NULL);

INSERT INTO team (id, name, owner_id) VALUES
    ('00000000-0000-0000-0000-000000000007'::uuid, 'Team', 'macro|seen@test.com'),
    ('00000000-0000-0000-0000-000000000008'::uuid, 'Other team', 'macro|other@test.com');

INSERT INTO team_user (user_id, team_id, team_role) VALUES
    ('macro|seen@test.com', '00000000-0000-0000-0000-000000000007'::uuid, 'owner'),
    ('macro|never@test.com', '00000000-0000-0000-0000-000000000007'::uuid, 'member'),
    ('macro|agent@test.com', '00000000-0000-0000-0000-000000000007'::uuid, 'member'),
    ('macro|closed@test.com', '00000000-0000-0000-0000-000000000007'::uuid, 'member'),
    ('macro|other@test.com', '00000000-0000-0000-0000-000000000008'::uuid, 'owner')
ON CONFLICT DO NOTHING;

INSERT INTO user_last_seen (user_id, seen_at) VALUES
    ('macro|seen@test.com', '2026-12-01T10:00:00Z'),
    ('macro|agent@test.com', '2026-12-02T10:00:00Z'),
    ('macro|other@test.com', '2026-12-03T10:00:00Z');

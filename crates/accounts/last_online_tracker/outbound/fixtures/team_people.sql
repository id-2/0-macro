INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES
    ('dddddddd-dddd-dddd-dddd-ddddddddddd1'::uuid, 'seen', 'seen@example.com', 'cus_seen'),
    ('dddddddd-dddd-dddd-dddd-ddddddddddd2'::uuid, 'never', 'never@example.com', 'cus_never'),
    ('dddddddd-dddd-dddd-dddd-ddddddddddd3'::uuid, 'agent', 'agent@example.com', 'cus_agent'),
    ('dddddddd-dddd-dddd-dddd-ddddddddddd4'::uuid, 'closed', 'closed@example.com', 'cus_closed'),
    ('dddddddd-dddd-dddd-dddd-ddddddddddd5'::uuid, 'other', 'other@example.com', 'cus_other');

INSERT INTO "User" (id, email, rox_user_id, "isAgent", "deactivatedAt") VALUES
    ('macro|seen@example.com', 'seen@example.com', 'dddddddd-dddd-dddd-dddd-ddddddddddd1'::uuid, FALSE, NULL),
    ('macro|never@example.com', 'never@example.com', 'dddddddd-dddd-dddd-dddd-ddddddddddd2'::uuid, FALSE, NULL),
    ('macro|agent@example.com', 'agent@example.com', 'dddddddd-dddd-dddd-dddd-ddddddddddd3'::uuid, TRUE, NULL),
    ('macro|closed@example.com', 'closed@example.com', 'dddddddd-dddd-dddd-dddd-ddddddddddd4'::uuid, FALSE, now()),
    ('macro|other@example.com', 'other@example.com', 'dddddddd-dddd-dddd-dddd-ddddddddddd5'::uuid, FALSE, NULL);

INSERT INTO team (id, name, owner_id) VALUES
    ('00000000-0000-0000-0000-000000000007'::uuid, 'Team', 'macro|seen@example.com'),
    ('00000000-0000-0000-0000-000000000008'::uuid, 'Other team', 'macro|other@example.com');

INSERT INTO team_user (user_id, team_id, team_role) VALUES
    ('macro|seen@example.com', '00000000-0000-0000-0000-000000000007'::uuid, 'owner'),
    ('macro|never@example.com', '00000000-0000-0000-0000-000000000007'::uuid, 'member'),
    ('macro|agent@example.com', '00000000-0000-0000-0000-000000000007'::uuid, 'member'),
    ('macro|closed@example.com', '00000000-0000-0000-0000-000000000007'::uuid, 'member'),
    ('macro|other@example.com', '00000000-0000-0000-0000-000000000008'::uuid, 'owner')
ON CONFLICT DO NOTHING;

INSERT INTO user_last_seen (user_id, seen_at) VALUES
    ('macro|seen@example.com', '2026-12-01T10:00:00Z'),
    ('macro|agent@example.com', '2026-12-02T10:00:00Z'),
    ('macro|other@example.com', '2026-12-03T10:00:00Z');

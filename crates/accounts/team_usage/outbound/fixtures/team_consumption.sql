INSERT INTO rox_user (id, username, email, stripe_customer_id)
SELECT ('dddddddd-dddd-dddd-dddd-dddddddddd' || n)::uuid, name, name || '@example.com', 'cus_' || name
FROM unnest(ARRAY['owner', 'late', 'gone', 'before', 'unlinked', 'other']) WITH ORDINALITY
    AS person(name, ordinal)
CROSS JOIN LATERAL (SELECT lpad(ordinal::text, 2, '0')) AS number(n);

INSERT INTO "User" (id, email, rox_user_id)
SELECT 'macro|' || email, email, id FROM rox_user;

INSERT INTO accounts (id, status)
SELECT ('0a' || substr(id::text, 3))::uuid, 'active' FROM rox_user WHERE username <> 'unlinked';
INSERT INTO account_user_links (account_id, user_profile_id, rox_user_id, is_primary)
SELECT ('0a' || substr(id::text, 3))::uuid, 'macro|' || email, id, TRUE
FROM rox_user WHERE username <> 'unlinked';

INSERT INTO team (id, name, owner_id) VALUES
    ('00000000-0000-0000-0000-000000000007'::uuid, 'Team', 'macro|owner@example.com'),
    ('00000000-0000-0000-0000-000000000008'::uuid, 'Other team', 'macro|other@example.com');
INSERT INTO team_user (user_id, team_id, team_role) VALUES
    ('macro|owner@example.com', '00000000-0000-0000-0000-000000000007'::uuid, 'owner'),
    ('macro|late@example.com', '00000000-0000-0000-0000-000000000007'::uuid, 'member'),
    ('macro|unlinked@example.com', '00000000-0000-0000-0000-000000000007'::uuid, 'member'),
    ('macro|other@example.com', '00000000-0000-0000-0000-000000000008'::uuid, 'owner')
ON CONFLICT DO NOTHING;

-- Who was on the team when. The triggers wrote the moment this ran.
DELETE FROM owner_team_membership_history;
INSERT INTO owner_team_membership_history
    (account_id, team_id, user_profile_id, role, valid_from, valid_until, ended_version)
SELECT ('0a' || substr(id::text, 3))::uuid, team::uuid, 'macro|' || email, role,
       since::timestamptz, until::timestamptz, CASE WHEN until IS NOT NULL THEN 1 END
FROM (VALUES
    -- A change of role in the middle of the period.
    ('owner', '00000000-0000-0000-0000-000000000007', 'admin', '2026-11-01T00:00:00Z', '2026-12-05T12:00:00Z'),
    ('owner', '00000000-0000-0000-0000-000000000007', 'owner', '2026-12-05T12:00:00Z', NULL),
    ('late', '00000000-0000-0000-0000-000000000008', 'member', '2026-11-01T00:00:00Z', '2026-12-10T08:00:00Z'),
    ('late', '00000000-0000-0000-0000-000000000007', 'member', '2026-12-10T08:00:00Z', NULL),
    ('gone', '00000000-0000-0000-0000-000000000007', 'member', '2026-11-20T00:00:00Z', '2026-12-15T10:00:00Z'),
    ('before', '00000000-0000-0000-0000-000000000007', 'member', '2026-11-01T00:00:00Z', '2026-12-01T00:00:00Z'),
    ('other', '00000000-0000-0000-0000-000000000008', 'owner', '2026-11-01T00:00:00Z', NULL)
) AS seat(name, team, role, since, until)
JOIN rox_user ON username = name;

INSERT INTO storage_accounts (owner_kind, owner_id, quota_bytes) VALUES
    ('account', '0adddddd-dddd-dddd-dddd-dddddddddd01'::uuid, 1000)
ON CONFLICT (owner_kind, owner_id) DO UPDATE SET quota_bytes = 1000;
UPDATE storage_accounts SET used_bytes = 25, usage_complete = TRUE
WHERE owner_id = '0adddddd-dddd-dddd-dddd-dddddddddd01'::uuid;

INSERT INTO bots (id, kind, name, handle, created_by, owner_user_id) VALUES
    ('0e000000-0000-0000-0000-000000000001'::uuid, 'owned', 'bot', 'bot', 'macro|owner@example.com', 'macro|owner@example.com');
INSERT INTO agent_api_keys (bot_id, provider, key_prefix, key_ciphertext, encryption_version, kms_key_id) VALUES
    ('0e000000-0000-0000-0000-000000000001'::uuid, 'openai', 'sk-', '\x01'::bytea, 1, 'key');

INSERT INTO ai_usage (
    id, feature, user_id, model, input_tokens, output_tokens, cache_read_input_tokens,
    cache_write_input_tokens, audio_seconds, provider_credits, total, agent_api_key_id, created_at
)
SELECT gen_random_uuid(), feature, 'macro|' || name || '@example.com', model, input, output, cached,
       written, audio, credits, total, own_key::uuid, at::timestamptz
FROM (VALUES
    -- Both ends of December in UTC, and an instant outside each.
    ('owner', 'chat', 'dear', 5000, 5000, 0, 0, NULL::float8, NULL::bigint, 9.0::real, NULL, '2026-11-30T23:59:59.999999Z'),
    ('owner', 'chat', 'dear', 10, 1, 100, 1000, NULL, NULL, 0.25, NULL, '2026-12-01T00:00:00Z'),
    ('owner', 'chat', 'dear', 20, 2, 0, 0, NULL, NULL, 0.5, NULL, '2026-12-31T23:59:59.999999Z'),
    ('owner', 'chat', 'dear', 5000, 5000, 0, 0, NULL, NULL, 9.0, NULL, '2027-01-01T00:00:00Z'),
    -- The instant the role changed: counted once.
    ('owner', 'automation', 'cheap', 30, 3, 0, 0, NULL, NULL, 0.001, NULL, '2026-12-05T12:00:00Z'),
    ('owner', 'automation', 'nameless', 40, 4, 0, 0, NULL, NULL, NULL, NULL, '2026-12-05T13:00:00Z'),
    ('owner', 'agent_session', 'dear', 50, 5, 0, 0, NULL, NULL, 7.0, '0e000000-0000-0000-0000-000000000001', '2026-12-05T14:00:00Z'),
    ('owner', 'bot_background', 'cloudflare-browser-run', 0, 0, 0, 0, NULL, 125000, 0.125, NULL, '2026-12-05T15:00:00Z'),
    ('owner', 'dictation', 'whisper-1', 0, 0, 0, 0, 1.5, NULL, 0.0625, NULL, '2026-12-05T16:00:00Z'),
    -- Before joining this team the calls were another team's.
    ('late', 'chat', 'dear', 5000, 5000, 0, 0, NULL, NULL, 9.0, NULL, '2026-12-10T07:59:59.999999Z'),
    ('late', 'chat', 'dear', 7, 7, 0, 0, NULL, NULL, 0.125, NULL, '2026-12-10T08:00:00Z'),
    ('gone', 'chat', 'dear', 8, 8, 0, 0, NULL, NULL, 1.0, NULL, '2026-12-15T09:59:59.999999Z'),
    ('gone', 'chat', 'dear', 5000, 5000, 0, 0, NULL, NULL, 9.0, NULL, '2026-12-15T10:00:00Z'),
    ('before', 'chat', 'dear', 5000, 5000, 0, 0, NULL, NULL, 9.0, NULL, '2026-12-02T00:00:00Z'),
    ('unlinked', 'chat', 'dear', 5000, 5000, 0, 0, NULL, NULL, 9.0, NULL, '2026-12-02T00:00:00Z'),
    ('other', 'chat', 'dear', 5000, 5000, 0, 0, NULL, NULL, 9.0, NULL, '2026-12-02T00:00:00Z')
) AS call(name, feature, model, input, output, cached, written, audio, credits, total, own_key, at);

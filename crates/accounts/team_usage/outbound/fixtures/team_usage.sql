INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES
    ('dddddddd-dddd-dddd-dddd-ddddddddddd1'::uuid, 'lead', 'lead@example.com', 'cus_lead'),
    ('dddddddd-dddd-dddd-dddd-ddddddddddd2'::uuid, 'member', 'member@example.com', 'cus_member'),
    ('dddddddd-dddd-dddd-dddd-ddddddddddd3'::uuid, 'agent', 'agent@example.com', 'cus_agent'),
    ('dddddddd-dddd-dddd-dddd-ddddddddddd4'::uuid, 'closed', 'closed@example.com', 'cus_closed'),
    ('dddddddd-dddd-dddd-dddd-ddddddddddd5'::uuid, 'other', 'other@example.com', 'cus_other');

INSERT INTO "User" (id, email, rox_user_id, "isAgent", "deactivatedAt") VALUES
    ('macro|lead@example.com', 'lead@example.com', 'dddddddd-dddd-dddd-dddd-ddddddddddd1'::uuid, FALSE, NULL),
    ('macro|member@example.com', 'member@example.com', 'dddddddd-dddd-dddd-dddd-ddddddddddd2'::uuid, FALSE, NULL),
    ('macro|agent@example.com', 'agent@example.com', 'dddddddd-dddd-dddd-dddd-ddddddddddd3'::uuid, TRUE, NULL),
    ('macro|closed@example.com', 'closed@example.com', 'dddddddd-dddd-dddd-dddd-ddddddddddd4'::uuid, FALSE, now()),
    ('macro|other@example.com', 'other@example.com', 'dddddddd-dddd-dddd-dddd-ddddddddddd5'::uuid, FALSE, NULL);

INSERT INTO team (id, name, owner_id) VALUES
    ('00000000-0000-0000-0000-000000000007'::uuid, 'Team', 'macro|lead@example.com'),
    ('00000000-0000-0000-0000-000000000008'::uuid, 'Other team', 'macro|other@example.com');

INSERT INTO team_user (user_id, team_id, team_role) VALUES
    ('macro|lead@example.com', '00000000-0000-0000-0000-000000000007'::uuid, 'owner'),
    ('macro|member@example.com', '00000000-0000-0000-0000-000000000007'::uuid, 'member'),
    ('macro|agent@example.com', '00000000-0000-0000-0000-000000000007'::uuid, 'member'),
    ('macro|closed@example.com', '00000000-0000-0000-0000-000000000007'::uuid, 'member'),
    ('macro|other@example.com', '00000000-0000-0000-0000-000000000008'::uuid, 'owner')
ON CONFLICT DO NOTHING;


INSERT INTO accounts (id, status) VALUES
    ('0a000000-0000-0000-0000-000000000001'::uuid, 'active');
INSERT INTO account_user_links (account_id, user_profile_id, rox_user_id, is_primary) VALUES
    ('0a000000-0000-0000-0000-000000000001'::uuid, 'macro|lead@example.com', 'dddddddd-dddd-dddd-dddd-ddddddddddd1'::uuid, TRUE);
-- Known to be on the team from the first counted call on.
UPDATE owner_team_membership_history SET valid_from = '2026-12-01T00:00:00Z';
INSERT INTO storage_accounts (owner_kind, owner_id, quota_bytes) VALUES
    ('account', '0a000000-0000-0000-0000-000000000001'::uuid, 1000)
ON CONFLICT (owner_kind, owner_id) DO UPDATE SET quota_bytes = 1000;
UPDATE storage_accounts SET used_bytes = 25, usage_complete = FALSE
WHERE owner_id = '0a000000-0000-0000-0000-000000000001'::uuid;

-- The lead: two sessions and one routine run in the period, one call before it.
INSERT INTO ai_usage (
    id, feature, user_id, model, input_tokens, output_tokens,
    cache_read_input_tokens, cache_write_input_tokens,
    agent_session_id, routine_run_id, agent_user_id, created_at
) VALUES
    ('0b000000-0000-0000-0000-000000000001'::uuid, 'chat', 'macro|lead@example.com', 'm', 10, 1, 100, 1000,
     '0c000000-0000-0000-0000-000000000001'::uuid, NULL, NULL, '2026-12-01T00:00:00Z'),
    ('0b000000-0000-0000-0000-000000000002'::uuid, 'chat', 'macro|lead@example.com', 'm', 20, 2, 0, 0,
     '0c000000-0000-0000-0000-000000000001'::uuid, NULL, 'macro|agent@example.com', '2026-12-02T00:00:00Z'),
    ('0b000000-0000-0000-0000-000000000003'::uuid, 'chat', 'macro|lead@example.com', 'm', 30, 3, 0, 0,
     '0c000000-0000-0000-0000-000000000002'::uuid, '0d000000-0000-0000-0000-000000000001'::uuid, NULL, '2026-12-03T00:00:00Z'),
    ('0b000000-0000-0000-0000-000000000004'::uuid, 'chat', 'macro|lead@example.com', 'm', 5000, 5000, 0, 0,
     '0c000000-0000-0000-0000-000000000003'::uuid, NULL, NULL, '2026-11-30T23:59:59Z'),
    ('0b000000-0000-0000-0000-000000000005'::uuid, 'chat', 'macro|other@example.com', 'm', 7, 7, 0, 0,
     NULL, NULL, NULL, '2026-12-03T00:00:00Z');

-- A signed-out Codex account keeps its row without a state.
INSERT INTO codex_connections (user_id, encrypted_state) VALUES
    ('macro|lead@example.com', '{}'::jsonb),
    ('macro|member@example.com', NULL);
INSERT INTO cursor_configs (user_id, key_ciphertext, encryption_version, kms_key_id) VALUES
    ('macro|member@example.com', '\x01'::bytea, 1, 'key');

INSERT INTO harnesses (id, name, team_id, created_by) VALUES
    ('0e000000-0000-0000-0000-000000000001'::uuid, 'one', '00000000-0000-0000-0000-000000000007'::uuid, 'macro|lead@example.com'),
    ('0e000000-0000-0000-0000-000000000002'::uuid, 'two', '00000000-0000-0000-0000-000000000007'::uuid, 'macro|lead@example.com'),
    ('0e000000-0000-0000-0000-000000000003'::uuid, 'three', '00000000-0000-0000-0000-000000000007'::uuid, 'macro|lead@example.com');
INSERT INTO provider_accounts (id, provider, external_account_id) VALUES
    ('0f000000-0000-0000-0000-000000000001'::uuid, 'claude', 'external');
INSERT INTO harness_account_logins (
    id, harness_id, provider_account_id, provider, signed_in_by, expires_at, signed_out_at
) VALUES
    ('0f000000-0000-0000-0000-000000000011'::uuid, '0e000000-0000-0000-0000-000000000001'::uuid,
     '0f000000-0000-0000-0000-000000000001'::uuid, 'claude', 'macro|lead@example.com', NULL, NULL),
    ('0f000000-0000-0000-0000-000000000012'::uuid, '0e000000-0000-0000-0000-000000000002'::uuid,
     '0f000000-0000-0000-0000-000000000001'::uuid, 'claude', 'macro|member@example.com', now() - interval '1 day', NULL),
    ('0f000000-0000-0000-0000-000000000013'::uuid, '0e000000-0000-0000-0000-000000000003'::uuid,
     '0f000000-0000-0000-0000-000000000001'::uuid, 'claude', 'macro|member@example.com', NULL, now());

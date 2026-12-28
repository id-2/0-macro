-- Replaces the calls of the overview's seed with ones at fixed moments. Both
-- profiles count as linked to their accounts from 3 December on.
DELETE FROM ai_usage;
UPDATE owner_profile_history SET valid_from = '2026-12-03T00:00:00Z';
INSERT INTO bots (id, kind, name, handle, created_by, owner_user_id) VALUES
    ('00000000-0000-7000-8000-0000000000e2', 'owned', 'bot', 'bot',
     'macro|boris@example.test', 'macro|boris@example.test');
INSERT INTO agent_api_keys (bot_id, provider, key_prefix, key_ciphertext, encryption_version,
                            kms_key_id) VALUES
    ('00000000-0000-7000-8000-0000000000e2', 'openai', 'sk-', '\x01', 1, 'key');
INSERT INTO ai_usage (id, feature, user_id, model, input_tokens, output_tokens, total,
                      count_usage, duration_ms, created_at) VALUES
    ('00000000-0000-7000-8000-0000000000f1', 'chat', 'macro|anna@example.test', 'model-a',
     100, 10, 1.0, TRUE, 400, '2026-12-03T00:00:00Z'),
    ('00000000-0000-7000-8000-0000000000f2', 'chat', 'macro|anna@example.test', 'model-a',
     50, 5, NULL, TRUE, 800, '2026-12-31T23:59:59.999999Z'),
    ('00000000-0000-7000-8000-0000000000f3', 'bot_background', 'macro|anna@example.test',
     'cloudflare-browser-run', 0, 0, 0.25, TRUE, 1000, '2026-12-10T12:00:00Z'),
    ('00000000-0000-7000-8000-0000000000f4', 'chat', 'macro|anna@example.test', 'model-a',
     10, 1, 0.5, TRUE, 400, '2026-12-02T23:59:59Z'),
    ('00000000-0000-7000-8000-0000000000f5', 'chat', 'macro|anna@example.test', 'model-a',
     10, 1, 9.0, TRUE, 400, '2027-01-01T00:00:00Z'),
    ('00000000-0000-7000-8000-0000000000f6', 'chat', 'macro|boris@example.test', 'model-b',
     200, 20, 2.0, TRUE, 400, '2026-12-20T00:00:00Z'),
    ('00000000-0000-7000-8000-0000000000f7', 'agent', 'macro|boris@example.test', 'model-b',
     200, 20, 0.75, TRUE, 400, '2026-12-20T00:00:00Z');
-- Paid by a key the bot's owner brought.
UPDATE ai_usage SET agent_api_key_id = (SELECT bot_id FROM agent_api_keys)
WHERE id = '00000000-0000-7000-8000-0000000000f7';

-- One person with a username in one workspace, one who never opened the app.
INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES
    ('00000000-0000-7000-8000-0000000000a1', 'anna', 'anna@example.test', 'cus_a'),
    ('00000000-0000-7000-8000-0000000000b1', 'boris', 'boris@example.test', 'cus_b');
INSERT INTO "User" (id, email, rox_user_id) VALUES
    ('macro|anna@example.test', 'anna@example.test', '00000000-0000-7000-8000-0000000000a1'),
    ('macro|boris@example.test', 'boris@example.test', '00000000-0000-7000-8000-0000000000b1');
INSERT INTO accounts (id, status, plan_tier, created_at) VALUES
    ('00000000-0000-7000-8000-0000000000a2', 'active', 'free', now() - interval '1 hour'),
    ('00000000-0000-7000-8000-0000000000b2', 'pending', 'free', now() - interval '60 days');
INSERT INTO account_user_links (account_id, rox_user_id, user_profile_id, is_primary) VALUES
    ('00000000-0000-7000-8000-0000000000a2', '00000000-0000-7000-8000-0000000000a1',
     'macro|anna@example.test', TRUE),
    ('00000000-0000-7000-8000-0000000000b2', '00000000-0000-7000-8000-0000000000b1',
     'macro|boris@example.test', TRUE);
INSERT INTO handles (normalized, owner_kind, account_id, state) VALUES
    ('anna', 'account', '00000000-0000-7000-8000-0000000000a2', 'active');
INSERT INTO user_last_seen (user_id, seen_at) VALUES ('macro|anna@example.test', now());
INSERT INTO team (id, name, owner_id, slug) VALUES
    ('00000000-0000-7000-8000-0000000000c1', 'Studio', 'macro|anna@example.test', 'STUD');
INSERT INTO team_user (user_id, team_id, team_role) VALUES
    ('macro|anna@example.test', '00000000-0000-7000-8000-0000000000c1', 'owner')
    ON CONFLICT DO NOTHING;
INSERT INTO ai_usage (id, feature, user_id, model, input_tokens, output_tokens, total,
                      count_usage, duration_ms) VALUES
    ('00000000-0000-7000-8000-0000000000d1', 'chat', 'macro|anna@example.test', 'model-a',
     100, 10, 0.5, TRUE, 400),
    ('00000000-0000-7000-8000-0000000000d2', 'chat', 'macro|anna@example.test', 'model-a',
     50, 5, NULL, TRUE, 800);
-- An IMAP mailbox that stopped syncing; its error text must never surface.
INSERT INTO email_links (id, rox_id, fusionauth_user_id, email_address, provider, is_sync_active,
                         needs_reauth, last_sync_error_at) VALUES
    ('00000000-0000-7000-8000-0000000000e1', 'macro|anna@example.test', 'fa-anna',
     'anna@mail.example.test', 'IMAP', TRUE, FALSE, now());
INSERT INTO import_run (user_id, source, status, error) VALUES
    ('macro|anna@example.test', 'notion', 'failed', 'token secret-value rejected');

-- Synthetic accounts for the owner admission check; the test always rolls this back.
-- a1..a6 are admitted before the stricter rule, b1..b4 never are.
CREATE TEMP TABLE site_check_seed (tag text, email text, handle text, status text, confirmed boolean, agent boolean);
INSERT INTO site_check_seed VALUES
  ('a1', 'configured@example.com', NULL, 'active', true, false),
  ('a2', 'a2@example.com', 'handled', 'active', true, false),
  ('a3', 'a3@example.com', NULL, 'active', true, false),
  ('a4', 'a4@example.com', NULL, 'active', true, false),
  ('a5', 'a5@example.com', 'granted', 'active', true, false),
  ('a6', 'a6@example.com', NULL, 'active', true, false),
  ('b1', 'b1@example.com', NULL, 'active', true, false),
  ('b2', 'b2@example.com', NULL, 'suspended', true, false),
  ('b3', 'b3@example.com', NULL, 'active', false, false),
  ('b4', 'b4@example.com', NULL, 'active', true, true);

INSERT INTO accounts (id, status)
  SELECT ('00000000-0000-4000-8000-0000000000' || tag)::uuid, status FROM site_check_seed;
INSERT INTO rox_user (id, username, email, stripe_customer_id, signup_confirmed)
  SELECT ('00000000-0000-4000-9000-0000000000' || tag)::uuid, 'site-check-' || tag, email, 'site-check-' || tag, confirmed
  FROM site_check_seed;
INSERT INTO "User" (id, email, rox_user_id, "isAgent")
  SELECT 'site-check|' || email, email, ('00000000-0000-4000-9000-0000000000' || tag)::uuid, agent FROM site_check_seed;
INSERT INTO account_user_links (account_id, user_profile_id, rox_user_id, is_primary)
  SELECT ('00000000-0000-4000-8000-0000000000' || tag)::uuid, 'site-check|' || email,
    ('00000000-0000-4000-9000-0000000000' || tag)::uuid, true
  FROM site_check_seed;
INSERT INTO handles (normalized, owner_kind, account_id, state)
  SELECT handle, 'account', ('00000000-0000-4000-8000-0000000000' || tag)::uuid, 'active'
  FROM site_check_seed WHERE handle IS NOT NULL;

-- a6's address is granted, but that grant belongs to a1.
INSERT INTO owner_platform_admins (email, account_id, revoked_at) VALUES
  ('old-address@example.com', '00000000-0000-4000-8000-0000000000a3', NULL),
  ('a4@example.com', NULL, NULL),
  ('granted@rox.one', NULL, NULL),
  ('a6@example.com', '00000000-0000-4000-8000-0000000000a1', NULL),
  ('b2@example.com', NULL, NULL),
  ('b3@example.com', NULL, NULL),
  ('b4@example.com', NULL, NULL);

INSERT INTO webauthn_credentials (id, account_id, credential_id, public_key_cose, revoked_at) VALUES
  (gen_random_uuid(), '00000000-0000-4000-8000-0000000000a1', 'site-check-1', 'x', NULL),
  (gen_random_uuid(), '00000000-0000-4000-8000-0000000000a2', 'site-check-2', 'x', now());

SET LOCAL lock_timeout = '3s';

-- A joined seat is written before compensatable billing/channel work. Do not
-- make it a candidate for ownership until that exact admission is confirmed.
ALTER TABLE team_user ADD COLUMN admission_id uuid;

-- A verified signup under transient team contention must stay pending without
-- starving other recoverable invitations or the email delivery loop.
ALTER TABLE owner_invitations
    ADD COLUMN signup_retry_at timestamptz NOT NULL DEFAULT now();
CREATE INDEX owner_invitations_signup_retry ON owner_invitations(signup_retry_at, created_at, invitation_id)
    WHERE state = 'pending' AND signup_account_id IS NOT NULL AND sent_at IS NOT NULL;

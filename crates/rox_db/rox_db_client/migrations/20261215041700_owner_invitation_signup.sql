SET LOCAL lock_timeout = '3s';

-- A verified signup and the mail receipt can commit in either order. The
-- candidate grants nothing until the matching invitation sees both facts.
ALTER TABLE owner_invitations
    ADD COLUMN signup_account_id uuid REFERENCES accounts(id) ON DELETE SET NULL;

CREATE INDEX owner_invitations_signup_recovery ON owner_invitations(created_at, invitation_id)
    WHERE state = 'pending' AND signup_account_id IS NOT NULL AND sent_at IS NOT NULL;

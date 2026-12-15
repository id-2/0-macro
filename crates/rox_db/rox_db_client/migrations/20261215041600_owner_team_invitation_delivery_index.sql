-- no-transaction
-- Keep this a single statement: SQLx sends it as a simple-query batch.
-- If interrupted before SQLx records success, drop this index concurrently
-- before retrying; a failed build can leave it INVALID.
CREATE INDEX CONCURRENTLY domain_outbox_team_invite_ready ON domain_outbox (available_at, id)
    WHERE event_type = 'team.invite.notification' AND published_at IS NULL;

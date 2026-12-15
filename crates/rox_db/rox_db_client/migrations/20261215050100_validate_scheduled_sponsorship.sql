SET LOCAL lock_timeout = '3s';

ALTER TABLE scheduled_sponsorship_terms
    VALIDATE CONSTRAINT scheduled_sponsorship_terms_action_fkey;

ALTER TABLE scheduled_sponsorship_consents
    VALIDATE CONSTRAINT scheduled_sponsorship_consents_action_fkey;

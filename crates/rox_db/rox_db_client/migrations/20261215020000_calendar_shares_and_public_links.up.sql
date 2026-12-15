-- Personal calendar sharing (free_busy / view / edit) and public calendar links (ASI-691).

CREATE TABLE IF NOT EXISTS calendar_shares (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    calendar_id UUID NOT NULL REFERENCES calendars(id) ON DELETE CASCADE,
    owner_user_id TEXT NOT NULL,
    recipient_email TEXT NOT NULL,
    recipient_user_id TEXT,
    role TEXT NOT NULL CHECK (role IN ('free_busy', 'view', 'edit')),
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'accepted', 'revoked')),
    invite_token TEXT NOT NULL UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX IF NOT EXISTS calendar_shares_active_recipient_idx
    ON calendar_shares (calendar_id, lower(recipient_email))
    WHERE status <> 'revoked';

CREATE INDEX IF NOT EXISTS calendar_shares_recipient_user_idx
    ON calendar_shares (recipient_user_id)
    WHERE recipient_user_id IS NOT NULL AND status <> 'revoked';

CREATE INDEX IF NOT EXISTS calendar_shares_recipient_email_idx
    ON calendar_shares (lower(recipient_email))
    WHERE status <> 'revoked';

CREATE INDEX IF NOT EXISTS calendar_shares_owner_idx
    ON calendar_shares (owner_user_id, calendar_id);

CREATE TABLE IF NOT EXISTS calendar_public_links (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    calendar_id UUID NOT NULL UNIQUE REFERENCES calendars(id) ON DELETE CASCADE,
    owner_user_id TEXT NOT NULL,
    token TEXT NOT NULL UNIQUE,
    enabled BOOLEAN NOT NULL DEFAULT true,
    show_event_titles BOOLEAN NOT NULL DEFAULT false,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS calendar_public_links_owner_idx
    ON calendar_public_links (owner_user_id);

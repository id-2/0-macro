-- RX-05..RX-08: Mailboxes, Team invite links v2, Team join applications, public profiles,
-- published channels, subscriptions, personal contact book, friendships, blocks and abuse reports.
-- Strictly additive migration.

CREATE TABLE IF NOT EXISTS public_profiles (
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('account', 'team')),
    owner_id UUID NOT NULL,
    visibility TEXT NOT NULL DEFAULT 'private' CHECK (visibility IN ('private', 'public')),
    display_name TEXT,
    bio TEXT,
    avatar_public_url TEXT,
    links JSONB NOT NULL DEFAULT '[]'::JSONB,
    show_rox_email BOOLEAN NOT NULL DEFAULT FALSE,
    allow_indexing BOOLEAN NOT NULL DEFAULT FALSE,
    dm_policy TEXT NOT NULL DEFAULT 'requests'
        CHECK (dm_policy IN ('everyone', 'requests', 'friends', 'nobody')),
    version BIGINT NOT NULL DEFAULT 1,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (owner_kind, owner_id)
);

CREATE TABLE IF NOT EXISTS published_channels (
    id UUID PRIMARY KEY,
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('account', 'team')),
    owner_id UUID NOT NULL,
    channel_id UUID NOT NULL,
    slug TEXT NOT NULL,
    title TEXT NOT NULL DEFAULT '',
    description TEXT,
    published_at TIMESTAMPTZ,
    unpublished_at TIMESTAMPTZ,
    subscription_policy TEXT NOT NULL DEFAULT 'open'
        CHECK (subscription_policy IN ('open', 'approval', 'closed')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (owner_kind, owner_id, slug)
);

CREATE INDEX IF NOT EXISTS idx_published_channels_active
    ON published_channels (owner_kind, owner_id)
    WHERE published_at IS NOT NULL AND unpublished_at IS NULL;

CREATE TABLE IF NOT EXISTS channel_subscriptions (
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    published_channel_id UUID NOT NULL REFERENCES published_channels(id) ON DELETE CASCADE,
    notifications_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    read_cursor TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (account_id, published_channel_id)
);

CREATE TABLE IF NOT EXISTS team_invite_links_v2 (
    id UUID PRIMARY KEY,
    team_id UUID NOT NULL,
    generation INT NOT NULL DEFAULT 1,
    token_hmac BYTEA NOT NULL UNIQUE,
    token_ciphertext BYTEA NOT NULL,
    max_uses INT CHECK (max_uses IS NULL OR max_uses > 0),
    uses_count INT NOT NULL DEFAULT 0 CHECK (uses_count >= 0),
    expires_at TIMESTAMPTZ,
    revoked_at TIMESTAMPTZ,
    created_by UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_team_invite_links_v2_team_active
    ON team_invite_links_v2 (team_id, generation)
    WHERE revoked_at IS NULL;

CREATE TABLE IF NOT EXISTS team_join_applications (
    id UUID PRIMARY KEY,
    team_id UUID NOT NULL,
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    status TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'approved', 'rejected', 'withdrawn', 'expired')),
    note TEXT,
    reviewed_by UUID,
    reviewed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_team_join_applications_pending
    ON team_join_applications (team_id, account_id)
    WHERE status = 'pending';

CREATE INDEX IF NOT EXISTS idx_team_join_applications_team_status
    ON team_join_applications (team_id, status, created_at DESC);

CREATE TABLE IF NOT EXISTS contact_book_entries (
    owner_account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    target_account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    nickname TEXT,
    private_note TEXT,
    tags TEXT[] NOT NULL DEFAULT '{}',
    is_favorite BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (owner_account_id, target_account_id),
    CHECK (owner_account_id <> target_account_id)
);

CREATE TABLE IF NOT EXISTS friendships (
    account_low UUID NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    account_high UUID NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    initiator_account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    status TEXT NOT NULL CHECK (status IN ('pending', 'accepted', 'declined', 'canceled', 'removed')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (account_low, account_high),
    CHECK (account_low < account_high),
    CHECK (initiator_account_id = account_low OR initiator_account_id = account_high)
);

CREATE INDEX IF NOT EXISTS idx_friendships_high
    ON friendships (account_high, status);

CREATE TABLE IF NOT EXISTS account_blocks (
    blocker_account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    blocked_account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    reason TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (blocker_account_id, blocked_account_id),
    CHECK (blocker_account_id <> blocked_account_id)
);

CREATE INDEX IF NOT EXISTS idx_account_blocks_blocked
    ON account_blocks (blocked_account_id);

CREATE TABLE IF NOT EXISTS abuse_reports (
    id UUID PRIMARY KEY,
    reporter_account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    target_kind TEXT NOT NULL CHECK (target_kind IN ('account', 'team', 'channel', 'message')),
    target_id UUID NOT NULL,
    category TEXT NOT NULL,
    summary TEXT,
    status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'reviewing', 'resolved', 'dismissed')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS rox_mailboxes (
    account_id UUID PRIMARY KEY REFERENCES accounts(id) ON DELETE RESTRICT,
    handle TEXT NOT NULL UNIQUE,
    state TEXT NOT NULL
        CHECK (state IN ('reserved', 'inbound_ready', 'outbound_ready', 'needs_setup', 'blocked')),
    inbound_ready BOOLEAN NOT NULL DEFAULT FALSE,
    outbound_ready BOOLEAN NOT NULL DEFAULT FALSE,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

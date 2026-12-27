-- One support conversation per workspace, tied to the workspace's id.
CREATE TABLE support_channel (
    team_id UUID PRIMARY KEY REFERENCES team (id) ON DELETE CASCADE,
    channel_id UUID NOT NULL UNIQUE REFERENCES comms_channels (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- What each operator has read. Operators are not channel participants, so the
-- channel's own read state cannot hold it.
CREATE TABLE support_channel_read (
    channel_id UUID NOT NULL REFERENCES support_channel (channel_id) ON DELETE CASCADE,
    operator_id TEXT NOT NULL,
    last_read_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (channel_id, operator_id)
);

-- Who wrote a reply that members see as support's. Kept for audit only and
-- never returned to members.
CREATE TABLE support_reply_author (
    message_id UUID PRIMARY KEY REFERENCES comms_messages (id) ON DELETE CASCADE,
    operator_id TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

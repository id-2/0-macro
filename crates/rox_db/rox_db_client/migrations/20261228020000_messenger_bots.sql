-- External chats of messengers a person reaches through a bot of their own
-- (Telegram, MAX, VK Teams, Bitrix24, Lark). The chat, its people, messages
-- and attachments are the generic `external_chat*` rows; what is the bot's own
-- (its token, the chats it sees, the send outbox) is here.
SET LOCAL lock_timeout = '5s';

-- Widened: every existing row satisfied the narrower check, so the new one is
-- never validated and the table is not scanned.
ALTER TABLE external_chat DROP CONSTRAINT external_chat_provider_check;
ALTER TABLE external_chat ADD CONSTRAINT external_chat_provider_check
    CHECK (provider IN ('whatsapp', 'telegram', 'max', 'vk_teams', 'bitrix24', 'lark')) NOT VALID;

-- One bot a person connected. The row outlives a disconnect, so the same bot
-- connected again keeps its chats; the token does not.
CREATE TABLE messenger_bot_account (
    id uuid PRIMARY KEY,
    user_id text NOT NULL REFERENCES "User"(id) ON DELETE CASCADE,
    provider text NOT NULL CHECK (provider IN ('telegram', 'max', 'vk_teams', 'bitrix24', 'lark')),
    -- Origin of the messenger's API the bot belongs to; a customer's own
    -- server for the services people host themselves.
    base_url text NOT NULL CHECK (octet_length(base_url) BETWEEN 1 AND 512),
    -- The bot's id and names at the messenger.
    bot_id text NOT NULL CHECK (octet_length(bot_id) BETWEEN 1 AND 256),
    bot_name text NOT NULL CHECK (octet_length(bot_name) <= 512),
    bot_username text CHECK (octet_length(bot_username) <= 256),
    -- The bot receives every message of its groups, not only commands and
    -- replies; null when the messenger does not say.
    reads_all_messages boolean,
    -- 'signed_out': the messenger refused the token.
    state text NOT NULL CHECK (state IN ('connected', 'signed_out', 'disconnected')),
    -- Consent generation: a new one with every connect and disconnect.
    generation bigint NOT NULL DEFAULT 0,
    -- The token, sealed by `rox_kms` and bound to this row and its provider.
    token_ciphertext bytea CHECK (octet_length(token_ciphertext) <= 8192),
    encryption_version smallint,
    kms_key_id text,
    connected_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    -- Reading new events: where the next read starts, when it is due (for an
    -- account being read, when its lease ends), and the lease of the reader.
    -- Lark's cursor names every added chat.
    poll_cursor text CHECK (octet_length(poll_cursor) <= 262144),
    next_poll_at timestamptz NOT NULL DEFAULT now(),
    lease_token uuid,
    poll_failures integer NOT NULL DEFAULT 0 CHECK (poll_failures >= 0),
    -- The last read that worked, and why the last one did not.
    last_synced_at timestamptz,
    last_error text CHECK (octet_length(last_error) <= 64),
    CONSTRAINT messenger_bot_account_token CHECK ((state = 'connected') = (token_ciphertext IS NOT NULL)
        AND (token_ciphertext IS NULL) = (encryption_version IS NULL)
        AND (token_ciphertext IS NULL) = (kms_key_id IS NULL)),
    UNIQUE (user_id, provider, base_url, bot_id)
);
-- One connected bot per person and messenger; and one reader per bot, since a
-- messenger gives each event to one reader only.
CREATE UNIQUE INDEX messenger_bot_account_active ON messenger_bot_account(user_id, provider) WHERE state = 'connected';
CREATE UNIQUE INDEX messenger_bot_account_bot ON messenger_bot_account(provider, base_url, bot_id) WHERE state = 'connected';
CREATE INDEX messenger_bot_account_poll ON messenger_bot_account(next_poll_at) WHERE state = 'connected';

-- The chats a bot is in, as its events showed them. Until its owner adds one
-- (`chat_id`), only its name is kept and its messages are dropped.
CREATE TABLE messenger_bot_chat (
    account_id uuid NOT NULL REFERENCES messenger_bot_account(id) ON DELETE CASCADE,
    remote_id text NOT NULL CHECK (octet_length(remote_id) BETWEEN 1 AND 256),
    kind text NOT NULL CHECK (kind IN ('group', 'direct')),
    title text NOT NULL CHECK (octet_length(title) <= 1024),
    -- The bot is still in the chat, and may write there.
    member boolean NOT NULL,
    can_post boolean NOT NULL,
    last_activity_at timestamptz NOT NULL,
    chat_id uuid REFERENCES external_chat(id) ON DELETE SET NULL,
    PRIMARY KEY (account_id, remote_id)
);
CREATE UNIQUE INDEX messenger_bot_chat_added ON messenger_bot_chat(chat_id) WHERE chat_id IS NOT NULL;
CREATE INDEX messenger_bot_chat_recent ON messenger_bot_chat(account_id, last_activity_at DESC);

-- Durable send intents and outcomes. 'sending' is written before the request
-- leaves: without an outcome by `claimed_until` it becomes 'unknown', and is
-- never sent again automatically.
CREATE TABLE messenger_bot_send (
    id uuid PRIMARY KEY,
    account_id uuid NOT NULL REFERENCES messenger_bot_account(id) ON DELETE CASCADE,
    chat_id uuid NOT NULL REFERENCES external_chat(id) ON DELETE CASCADE,
    user_id text NOT NULL,
    idempotency_key uuid NOT NULL,
    request_sha256 bytea NOT NULL CHECK (octet_length(request_sha256) = 32),
    payload jsonb NOT NULL CHECK (pg_column_size(payload) <= 1048576),
    generation bigint NOT NULL,
    chat_sequence bigint NOT NULL,
    state text NOT NULL DEFAULT 'pending' CHECK (state IN ('pending', 'sending', 'unknown', 'accepted', 'failed')),
    -- Not before this: a messenger asked to wait, or could not be reached.
    retry_at timestamptz NOT NULL DEFAULT now(),
    claimed_until timestamptz,
    message_id uuid REFERENCES external_chat_message(id) ON DELETE SET NULL,
    error_code text CHECK (octet_length(error_code) <= 64),
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    -- W3C trace context of the request that recorded the send.
    traceparent text CHECK (octet_length(traceparent) <= 256),
    CHECK ((state = 'sending') = (claimed_until IS NOT NULL)),
    UNIQUE (chat_id, user_id, idempotency_key),
    UNIQUE (chat_id, chat_sequence)
);
CREATE INDEX messenger_bot_send_due ON messenger_bot_send(retry_at) WHERE state IN ('pending', 'sending');
CREATE INDEX messenger_bot_send_order ON messenger_bot_send(chat_id, chat_sequence) WHERE state IN ('pending', 'sending');
CREATE INDEX messenger_bot_send_busy ON messenger_bot_send(account_id) WHERE state = 'sending';
CREATE INDEX messenger_bot_send_account ON messenger_bot_send(account_id, state);
CREATE INDEX messenger_bot_send_open ON messenger_bot_send(chat_id, user_id, chat_sequence DESC) WHERE state <> 'accepted';
CREATE INDEX messenger_bot_send_message ON messenger_bot_send(message_id, user_id, created_at DESC) WHERE message_id IS NOT NULL;

-- One channel post per (install, idempotency key): a repeated `messages.post`
-- from an extension returns the first post's message id instead of posting again.
CREATE TABLE IF NOT EXISTS extension_message_posts (
    install_id      UUID        NOT NULL REFERENCES extension_installs (id) ON DELETE CASCADE,
    idempotency_key TEXT        NOT NULL CHECK (length(idempotency_key) BETWEEN 1 AND 256),
    message_id      UUID        NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (install_id, idempotency_key)
);

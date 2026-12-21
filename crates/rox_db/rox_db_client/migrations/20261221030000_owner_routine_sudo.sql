-- Owner sudo is limited to the routine allocation scope; it is not a login step-up.
SET LOCAL lock_timeout = '3s';

CREATE TABLE owner_sudo_previews (
    preview_id UUID PRIMARY KEY,
    owner_account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    session_fingerprint BYTEA NOT NULL CHECK (octet_length(session_fingerprint) = 32),
    challenge TEXT NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    UNIQUE (owner_account_id, session_fingerprint)
);
CREATE INDEX owner_sudo_previews_expiry ON owner_sudo_previews (expires_at);

CREATE TABLE owner_sudo_sessions (
    owner_account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    session_fingerprint BYTEA NOT NULL CHECK (octet_length(session_fingerprint) = 32),
    credential_id UUID NOT NULL REFERENCES webauthn_credentials(id) ON DELETE CASCADE,
    granted_at TIMESTAMPTZ NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL CHECK (expires_at > granted_at AND expires_at <= granted_at + interval '15 minutes'),
    revoked_at TIMESTAMPTZ,
    PRIMARY KEY (owner_account_id, session_fingerprint)
);
CREATE INDEX owner_sudo_sessions_expiry ON owner_sudo_sessions (expires_at);

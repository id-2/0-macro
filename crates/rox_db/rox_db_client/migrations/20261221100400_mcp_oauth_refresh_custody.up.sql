ALTER TABLE mcp_oauth_refresh_token_bindings
    ADD COLUMN upstream_ciphertext bytea,
    ADD COLUMN upstream_kms_key_id text,
    ADD COLUMN upstream_scheme_version smallint,
    ADD COLUMN rotation_claim_expires_at timestamptz,
    ADD CONSTRAINT mcp_oauth_refresh_secret_complete CHECK (
        num_nonnulls(upstream_ciphertext, upstream_kms_key_id, upstream_scheme_version) IN (0, 3)
    );

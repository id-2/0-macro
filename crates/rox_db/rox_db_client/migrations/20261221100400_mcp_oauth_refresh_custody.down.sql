ALTER TABLE mcp_oauth_refresh_token_bindings
    DROP CONSTRAINT mcp_oauth_refresh_secret_complete,
    DROP COLUMN rotation_claim_expires_at,
    DROP COLUMN upstream_scheme_version,
    DROP COLUMN upstream_kms_key_id,
    DROP COLUMN upstream_ciphertext;

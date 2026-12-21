-- Sparse identities of imported lines at the revision that established their positions.
-- A writer unaware of this metadata changes revision but not onboarding_revision:
-- a newer binary must then preserve the uncertain lines rather than delete by text.
ALTER TABLE memory_explicit
    ADD COLUMN onboarding_revision BIGINT,
    ADD COLUMN onboarding_lines JSONB NOT NULL DEFAULT '[]'::jsonb;

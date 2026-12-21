-- Standalone Skills service schema: versioned immutable revisions, runtime installation toggles,
-- SHA-256 digest-pinned bindings for agents, routines, and teammates, and a durable session load/unload journal.

CREATE TABLE skills (
    id                      UUID        PRIMARY KEY,
    slug                    TEXT        NOT NULL CHECK (char_length(slug) BETWEEN 1 AND 128),
    scope_kind              TEXT        NOT NULL CHECK (scope_kind IN ('system', 'personal', 'team', 'extension')),
    owner_user_id           TEXT        NULL CHECK (owner_user_id IS NULL OR char_length(owner_user_id) <= 255),
    owner_team_id           UUID        NULL,
    extension_package_id    TEXT        NULL CHECK (extension_package_id IS NULL OR char_length(extension_package_id) <= 255),
    forked_from_skill_id    UUID        NULL REFERENCES skills(id) ON DELETE SET NULL,
    title                   TEXT        NOT NULL CHECK (char_length(title) BETWEEN 1 AND 200),
    description             TEXT        NOT NULL DEFAULT '' CHECK (char_length(description) <= 2000),
    tags                    TEXT[]      NOT NULL DEFAULT '{}',
    latest_revision_id      UUID        NULL,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    archived_at             TIMESTAMPTZ NULL,
    CONSTRAINT skills_scope_owner_check CHECK (
        (scope_kind = 'system' AND owner_user_id IS NULL AND owner_team_id IS NULL AND extension_package_id IS NULL)
        OR (scope_kind = 'personal' AND owner_user_id IS NOT NULL AND owner_team_id IS NULL AND extension_package_id IS NULL)
        OR (scope_kind = 'team' AND owner_team_id IS NOT NULL AND extension_package_id IS NULL)
        OR (scope_kind = 'extension' AND extension_package_id IS NOT NULL AND owner_user_id IS NULL AND owner_team_id IS NULL)
    )
);

CREATE UNIQUE INDEX skills_system_slug_uidx
    ON skills (slug)
    WHERE scope_kind = 'system' AND archived_at IS NULL;

CREATE UNIQUE INDEX skills_personal_owner_slug_uidx
    ON skills (owner_user_id, slug)
    WHERE scope_kind = 'personal' AND archived_at IS NULL;

CREATE UNIQUE INDEX skills_team_owner_slug_uidx
    ON skills (owner_team_id, slug)
    WHERE scope_kind = 'team' AND archived_at IS NULL;

CREATE UNIQUE INDEX skills_extension_package_slug_uidx
    ON skills (extension_package_id, slug)
    WHERE scope_kind = 'extension' AND archived_at IS NULL;

CREATE INDEX skills_owner_user_updated_idx
    ON skills (owner_user_id, updated_at DESC)
    WHERE owner_user_id IS NOT NULL;

CREATE INDEX skills_owner_team_updated_idx
    ON skills (owner_team_id, updated_at DESC)
    WHERE owner_team_id IS NOT NULL;

CREATE INDEX skills_scope_updated_idx
    ON skills (scope_kind, updated_at DESC);

CREATE TABLE skill_revisions (
    id              UUID        PRIMARY KEY,
    skill_id        UUID        NOT NULL REFERENCES skills(id) ON DELETE CASCADE,
    revision_number INTEGER     NOT NULL CHECK (revision_number >= 1),
    content_sha256  TEXT        NOT NULL CHECK (char_length(content_sha256) = 64),
    markdown_body   TEXT        NOT NULL CHECK (char_length(markdown_body) <= 262144),
    frontmatter_json JSONB      NOT NULL DEFAULT '{}'::jsonb,
    created_by      TEXT        NOT NULL CHECK (char_length(created_by) <= 255),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT skill_revisions_skill_number_unique UNIQUE (skill_id, revision_number)
);

ALTER TABLE skills
    ADD CONSTRAINT skills_latest_revision_fk
    FOREIGN KEY (latest_revision_id)
    REFERENCES skill_revisions(id)
    DEFERRABLE INITIALLY DEFERRED;

CREATE OR REPLACE FUNCTION prevent_skill_revision_update()
RETURNS TRIGGER AS $$
BEGIN
    RAISE EXCEPTION 'skill_revisions rows are immutable and append-only';
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER skill_revisions_immutable_update
    BEFORE UPDATE ON skill_revisions
    FOR EACH ROW
    EXECUTE FUNCTION prevent_skill_revision_update();

CREATE TABLE skill_installations (
    id                  UUID        PRIMARY KEY,
    skill_id            UUID        NOT NULL REFERENCES skills(id) ON DELETE CASCADE,
    installer_kind      TEXT        NOT NULL CHECK (installer_kind IN ('user', 'team')),
    user_id             TEXT        NULL CHECK (user_id IS NULL OR char_length(user_id) <= 255),
    team_id             UUID        NULL,
    enabled             BOOLEAN     NOT NULL DEFAULT TRUE,
    pinned_revision_id  UUID        NULL REFERENCES skill_revisions(id) ON DELETE SET NULL,
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT skill_installations_installer_check CHECK (
        (installer_kind = 'user' AND user_id IS NOT NULL AND team_id IS NULL)
        OR (installer_kind = 'team' AND team_id IS NOT NULL AND user_id IS NULL)
    )
);

CREATE UNIQUE INDEX skill_installations_user_skill_uidx
    ON skill_installations (user_id, skill_id)
    WHERE installer_kind = 'user';

CREATE UNIQUE INDEX skill_installations_team_skill_uidx
    ON skill_installations (team_id, skill_id)
    WHERE installer_kind = 'team';

CREATE INDEX skill_installations_skill_idx
    ON skill_installations (skill_id);

CREATE TABLE skill_bindings (
    id                  UUID        PRIMARY KEY,
    target_kind         TEXT        NOT NULL CHECK (target_kind IN ('agent', 'routine', 'teammate')),
    target_id           TEXT        NOT NULL CHECK (char_length(target_id) BETWEEN 1 AND 255),
    skill_id            UUID        NOT NULL REFERENCES skills(id) ON DELETE CASCADE,
    pinned_revision_id  UUID        NOT NULL REFERENCES skill_revisions(id) ON DELETE RESTRICT,
    pinned_sha256       TEXT        NOT NULL CHECK (char_length(pinned_sha256) = 64),
    created_by          TEXT        NOT NULL CHECK (char_length(created_by) <= 255),
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT skill_bindings_target_skill_unique UNIQUE (target_kind, target_id, skill_id)
);

CREATE INDEX skill_bindings_target_idx
    ON skill_bindings (target_kind, target_id, created_at DESC);

CREATE INDEX skill_bindings_skill_idx
    ON skill_bindings (skill_id);

CREATE TABLE skill_session_journal (
    id          UUID        PRIMARY KEY,
    session_id  TEXT        NOT NULL CHECK (char_length(session_id) BETWEEN 1 AND 255),
    user_id     TEXT        NOT NULL CHECK (char_length(user_id) <= 255),
    skill_id    UUID        NOT NULL REFERENCES skills(id) ON DELETE CASCADE,
    revision_id UUID        NOT NULL REFERENCES skill_revisions(id) ON DELETE RESTRICT,
    action      TEXT        NOT NULL CHECK (action IN ('loaded', 'unloaded')),
    -- The user message (counted from 0) a routed load rode with; NULL for explicit loads.
    request_index INTEGER   NULL CHECK (request_index IS NULL OR request_index >= 0),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX skill_session_journal_session_order_idx
    ON skill_session_journal (session_id, user_id, created_at ASC, id ASC);

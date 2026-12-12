SET LOCAL lock_timeout = '5s';

CREATE TABLE public.kb_databases (
    id UUID PRIMARY KEY,
    user_id TEXT NOT NULL,
    team_id TEXT NULL,
    root_project_id TEXT NOT NULL UNIQUE REFERENCES public."Project"("id") ON DELETE CASCADE,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    is_default_inbox BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ NULL
);

CREATE UNIQUE INDEX idx_kb_databases_user_default_inbox
    ON public.kb_databases (user_id)
    WHERE is_default_inbox = TRUE AND deleted_at IS NULL;

CREATE INDEX idx_kb_databases_user_id
    ON public.kb_databases (user_id)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_kb_databases_team_id
    ON public.kb_databases (team_id)
    WHERE team_id IS NOT NULL AND deleted_at IS NULL;

CREATE TABLE public.kb_group_meta (
    project_id TEXT PRIMARY KEY REFERENCES public."Project"("id") ON DELETE CASCADE,
    kb_database_id UUID NOT NULL REFERENCES public.kb_databases(id) ON DELETE CASCADE,
    is_inbox_group BOOLEAN NOT NULL DEFAULT FALSE,
    icon TEXT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_kb_group_meta_database_id
    ON public.kb_group_meta (kb_database_id);

CREATE TABLE public.kb_record_meta (
    document_id TEXT PRIMARY KEY REFERENCES public."Document"("id") ON DELETE CASCADE,
    kb_database_id UUID NOT NULL REFERENCES public.kb_databases(id) ON DELETE CASCADE,
    title_snapshot TEXT NOT NULL DEFAULT '',
    inbox_state TEXT NOT NULL DEFAULT 'inbox'
        CHECK (inbox_state IN ('inbox', 'filed', 'archived')),
    capture_source TEXT NOT NULL DEFAULT 'upload'
        CHECK (capture_source IN ('upload', 'drag_drop', 'quick_capture', 'web_clipper', 'mail_forward', 'share', 'mcp', 'seed')),
    source_url TEXT NULL,
    source_meta JSONB NOT NULL DEFAULT '{}'::jsonb,
    byte_size BIGINT NOT NULL DEFAULT 0,
    content_sha256 TEXT NULL,
    extracted_text TEXT NOT NULL DEFAULT '',
    search_tsv TSVECTOR GENERATED ALWAYS AS (
        setweight(to_tsvector('simple', coalesce(title_snapshot, '')), 'A') ||
        setweight(to_tsvector('simple', coalesce(source_url, '')), 'B') ||
        setweight(to_tsvector('english', left(coalesce(extracted_text, ''), 262144)), 'C')
    ) STORED,
    embedding vector(1536) NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_kb_record_meta_db_state_updated
    ON public.kb_record_meta (kb_database_id, inbox_state, updated_at DESC);

CREATE INDEX idx_kb_record_meta_search_tsv
    ON public.kb_record_meta USING GIN (search_tsv);

CREATE INDEX idx_kb_record_meta_title_trgm
    ON public.kb_record_meta USING GIN (title_snapshot gin_trgm_ops);

CREATE INDEX idx_kb_record_meta_embedding_hnsw
    ON public.kb_record_meta USING hnsw (embedding vector_cosine_ops)
    WHERE embedding IS NOT NULL;

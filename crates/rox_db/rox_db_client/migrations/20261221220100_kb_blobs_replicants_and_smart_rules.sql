SET LOCAL lock_timeout = '5s';

ALTER TABLE public.kb_record_meta
    ADD COLUMN content_location TEXT NULL,
    ADD COLUMN mime_type TEXT NULL;

CREATE TABLE public.kb_record_groups (
    record_id TEXT NOT NULL REFERENCES public."Document"("id") ON DELETE CASCADE,
    group_id TEXT NOT NULL REFERENCES public."Project"("id") ON DELETE CASCADE,
    database_id UUID NOT NULL REFERENCES public.kb_databases(id) ON DELETE CASCADE,
    is_primary BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (record_id, group_id)
);

CREATE INDEX idx_kb_record_groups_group_id
    ON public.kb_record_groups (group_id);

CREATE INDEX idx_kb_record_groups_database_id
    ON public.kb_record_groups (database_id);

INSERT INTO public.kb_record_groups (record_id, group_id, database_id, is_primary, created_at)
SELECT rm.document_id, d."projectId", rm.kb_database_id, TRUE, rm.created_at
FROM public.kb_record_meta rm
JOIN public."Document" d ON d.id = rm.document_id AND d."deletedAt" IS NULL
JOIN public.kb_group_meta gm ON gm.project_id = d."projectId" AND gm.is_inbox_group = FALSE
WHERE d."projectId" IS NOT NULL
ON CONFLICT (record_id, group_id) DO NOTHING;

CREATE TABLE public.kb_smart_rules (
    id UUID PRIMARY KEY,
    database_id UUID NOT NULL REFERENCES public.kb_databases(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    trigger_kind TEXT NOT NULL
        CHECK (trigger_kind IN ('on_import', 'on_tag', 'scheduled', 'manual')),
    filter_query TEXT NOT NULL DEFAULT '',
    actions_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    schedule_interval_minutes INTEGER NULL
        CHECK (schedule_interval_minutes BETWEEN 15 AND 43200),
    next_run_at TIMESTAMPTZ NULL,
    last_run_at TIMESTAMPTZ NULL,
    created_by TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK ((trigger_kind = 'scheduled') = (schedule_interval_minutes IS NOT NULL))
);

CREATE INDEX idx_kb_smart_rules_due
    ON public.kb_smart_rules (next_run_at)
    WHERE enabled = TRUE AND trigger_kind = 'scheduled';

CREATE INDEX idx_kb_smart_rules_database_trigger
    ON public.kb_smart_rules (database_id, trigger_kind)
    WHERE enabled = TRUE;

SET LOCAL lock_timeout = '5s';

DROP INDEX IF EXISTS public.idx_kb_record_meta_title_trgm;
DROP TABLE IF EXISTS public.kb_record_meta;
DROP TABLE IF EXISTS public.kb_group_meta;
DROP TABLE IF EXISTS public.kb_databases;

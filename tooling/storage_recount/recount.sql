-- Run by recount.py, which sets :step to plan or execute. Everything up to the
-- last part only reads RoxDB; its own tables are temporary.
SET application_name = 'storage_recount';
SET lock_timeout = '5s';

CREATE TEMP TABLE listed (
    kind TEXT NOT NULL,
    id TEXT NOT NULL,
    version TEXT NOT NULL,
    size_bytes BIGINT NOT NULL
);
CREATE TEMP TABLE missing_version (
    account_id UUID NOT NULL,
    document_id TEXT NOT NULL,
    version_kind TEXT NOT NULL,
    version_id BIGINT NOT NULL,
    -- NULL when the bucket has no object for it.
    size_bytes BIGINT
);
CREATE TEMP TABLE account_plan (
    account_id UUID PRIMARY KEY,
    used_bytes BIGINT NOT NULL,
    add_bytes BIGINT NOT NULL,
    add_versions BIGINT NOT NULL,
    no_object BIGINT NOT NULL,
    word_estimates BIGINT NOT NULL,
    state TEXT NOT NULL
);
-- listing goes here
-- A document that changed hands can have the same version under two owners.
CREATE INDEX ON listed (kind, id, version);
ANALYZE listed;

SET default_transaction_read_only = on;

-- Every version without a counted size, of documents people own, whenever it
-- was stored: servers without this accounting may have run again since.
-- Documents with a storage_object_providers row were counted by their
-- reservation.
INSERT INTO missing_version
SELECT l.account_id, d.id, 'instance', i.id,
       (SELECT MAX(o.size_bytes) FROM listed o
        WHERE o.kind = 'version' AND o.id = d.id AND o.version = i.id::text)
FROM "DocumentInstance" i
JOIN "Document" d ON d.id = i."documentId"
JOIN account_user_links l ON l.user_profile_id = d.owner
WHERE NOT EXISTS (
          SELECT 1 FROM document_storage_usage u
          WHERE u.document_id = d.id AND u.version_kind = 'instance' AND u.version_id = i.id
      )
  AND NOT EXISTS (SELECT 1 FROM storage_object_providers p WHERE p.object_id = d.id);

-- A Word upload is gone after a day. What is left of it are its parts, or the
-- original when it had none.
INSERT INTO missing_version
SELECT l.account_id, d.id, 'bom', b.id,
       COALESCE(
           (SELECT SUM(part.size_bytes)::BIGINT FROM (
                SELECT DISTINCT o.id, o.size_bytes
                FROM "BomPart" bp
                JOIN listed o ON o.kind = 'part' AND o.id = lower(bp.sha) AND o.version = ''
                WHERE bp."documentBomId" = b.id
            ) AS part),
           (SELECT MAX(o.size_bytes) FROM listed o
            WHERE o.kind = 'original' AND o.id = d.id AND o.version = ''
              AND NOT EXISTS (
                  SELECT 1 FROM "DocumentBom" later
                  WHERE later."documentId" = d.id AND later.id > b.id
              ))
       )
FROM "DocumentBom" b
JOIN "Document" d ON d.id = b."documentId"
JOIN account_user_links l ON l.user_profile_id = d.owner
WHERE NOT EXISTS (
          SELECT 1 FROM document_storage_usage u
          WHERE u.document_id = d.id AND u.version_kind = 'bom' AND u.version_id = b.id
      )
  AND NOT EXISTS (SELECT 1 FROM storage_object_providers p WHERE p.object_id = d.id);

-- Markdown lives in the sync service, so its versions need no object.
DELETE FROM missing_version m USING "Document" d
WHERE m.size_bytes IS NULL AND d.id = m.document_id AND d."fileType" = 'md';

-- Due: not marked exact, or marked exact with stored versions nobody counted.
-- An account whose total is not the sum of its rows is left alone: adding to
-- a wrong number would only hide it.
INSERT INTO account_plan
SELECT owned.account_id, COALESCE(s.used_bytes, 0),
       COALESCE(m.add_bytes, 0), COALESCE(m.add_versions, 0),
       COALESCE(m.no_object, 0), COALESCE(m.word_estimates, 0),
       CASE
           WHEN COALESCE(s.usage_complete, TRUE) AND COALESCE(m.add_versions, 0) = 0
               THEN 'complete'
           WHEN s.used_bytes <> counted.bytes + reserved.bytes THEN 'differs'
           ELSE 'due'
       END
FROM (
    SELECT owner_id AS account_id FROM storage_accounts WHERE owner_kind = 'account'
    UNION
    SELECT account_id FROM missing_version
) owned
LEFT JOIN storage_accounts s ON s.owner_kind = 'account' AND s.owner_id = owned.account_id
LEFT JOIN (
    SELECT account_id,
           SUM(size_bytes)::BIGINT AS add_bytes,
           COUNT(size_bytes) AS add_versions,
           COUNT(*) FILTER (WHERE size_bytes IS NULL) AS no_object,
           COUNT(size_bytes) FILTER (WHERE version_kind = 'bom') AS word_estimates
    FROM missing_version GROUP BY account_id
) m ON m.account_id = owned.account_id
CROSS JOIN LATERAL (
    SELECT COALESCE(SUM(u.size_bytes), 0)::BIGINT AS bytes
    FROM document_storage_usage u WHERE u.account_id = s.owner_id
) counted
CROSS JOIN LATERAL (
    SELECT COALESCE(SUM(p.size_bytes), 0)::BIGINT AS bytes
    FROM storage_object_providers p
    WHERE p.owner_kind = 'account' AND p.owner_id = s.owner_id
) reserved;

SELECT :'step' = 'plan' AS planning, :'step' = 'execute' AS executing \gset

\if :planning
SELECT json_build_object(
    'kind', 'account', 'account', account_id, 'used_bytes', used_bytes,
    'add_bytes', add_bytes, 'add_versions', add_versions,
    'no_object', no_object, 'word_estimates', word_estimates, 'state', state
) FROM account_plan
WHERE state <> 'complete'
ORDER BY account_id;

SELECT json_build_object(
    'kind', 'total',
    'due', COUNT(*) FILTER (WHERE state = 'due'),
    'differs', COUNT(*) FILTER (WHERE state = 'differs'),
    'complete', COUNT(*) FILTER (WHERE state = 'complete'),
    'add_bytes', COALESCE(SUM(add_bytes) FILTER (WHERE state = 'due'), 0),
    'add_versions', COALESCE(SUM(add_versions) FILTER (WHERE state = 'due'), 0),
    'word_estimates', COALESCE(SUM(word_estimates) FILTER (WHERE state = 'due'), 0),
    'no_object', COALESCE(SUM(no_object) FILTER (WHERE state = 'due'), 0)
) FROM account_plan;
\endif

\if :executing
CREATE INDEX ON missing_version (account_id);
SET default_transaction_read_only = off;

-- Rows go in before the account is touched, in key order, which is the order
-- an upload takes the same locks in. An upload that recorded a version first
-- keeps its size; one that comes later replaces ours.
CREATE FUNCTION pg_temp.recount_account(counted UUID, run_at TIMESTAMPTZ)
RETURNS json LANGUAGE plpgsql AS $$
DECLARE
    versions BIGINT;
    bytes BIGINT;
BEGIN
    WITH added AS (
        INSERT INTO document_storage_usage
            (document_id, version_kind, version_id, account_id, size_bytes, created_at)
        SELECT d.id, m.version_kind, m.version_id, l.account_id, m.size_bytes, run_at
        FROM missing_version m
        JOIN "Document" d ON d.id = m.document_id
        JOIN account_user_links l
            ON l.user_profile_id = d.owner AND l.account_id = m.account_id
        WHERE m.account_id = counted AND m.size_bytes IS NOT NULL
          AND NOT EXISTS (SELECT 1 FROM storage_object_providers p WHERE p.object_id = d.id)
        ORDER BY 1, 2, 3
        ON CONFLICT DO NOTHING
        RETURNING size_bytes
    )
    SELECT COUNT(*), COALESCE(SUM(size_bytes), 0) INTO versions, bytes FROM added;

    UPDATE storage_accounts
    SET usage_complete = TRUE, updated_at = now()
    WHERE owner_kind = 'account' AND owner_id = counted;

    RETURN json_build_object(
        'kind', 'counted', 'account', counted, 'versions', versions, 'bytes', bytes
    );
END;
$$;

-- One statement, and so one transaction, per account.
SELECT format('SELECT pg_temp.recount_account(%L, %L)', account_id, :'run_at')
FROM account_plan WHERE state = 'due' ORDER BY account_id \gexec
\endif

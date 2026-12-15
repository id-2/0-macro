-- Archiving retains team.owner_id for attribution, not access. Personal
-- ownership of a paired machine is independent of its sharing grants.
CREATE OR REPLACE FUNCTION harness_access_level(p_harness uuid, p_user text)
RETURNS "AccessLevel"
LANGUAGE sql
STABLE
AS $$
    SELECT CASE
        WHEN h.computer_id IS NOT NULL THEN (
            SELECT CASE
                WHEN t.owner_id = p_user OR tu.team_role IN ('owner', 'admin')
                    THEN 'owner'::"AccessLevel"
                WHEN tu.user_id IS NOT NULL THEN 'edit'::"AccessLevel"
            END
            FROM hosted_runtime c
            JOIN team t ON t.id = c.team_id AND t.archived_at IS NULL
            LEFT JOIN team_user tu ON tu.team_id = c.team_id AND tu.user_id = p_user
            WHERE c.id = h.computer_id
        )
        WHEN COALESCE(h.owner_user_id, h.created_by) = p_user THEN 'owner'::"AccessLevel"
        ELSE (
            SELECT max(ea.access_level)
            FROM entity_access ea
            WHERE ea.entity_id = h.id
              AND ea.entity_type = 'harness'
              AND (
                (
                    ea.source_type = 'team'
                    AND ea.source_id IN (
                        SELECT tu.team_id::text FROM team_user tu
                        JOIN team t ON t.id = tu.team_id AND t.archived_at IS NULL
                        WHERE tu.user_id = p_user
                    )
                )
                OR (
                    ea.source_type = 'user'
                    AND ea.source_id = p_user
                    AND EXISTS (
                        SELECT 1
                        FROM team_user mine
                        JOIN team t ON t.id = mine.team_id AND t.archived_at IS NULL
                        JOIN team_user theirs ON theirs.team_id = mine.team_id
                        WHERE mine.user_id = p_user
                          AND theirs.user_id = COALESCE(h.owner_user_id, h.created_by)
                    )
                )
              )
        )
    END
    FROM harnesses h
    WHERE h.id = p_harness AND h.deleted_at IS NULL
$$;

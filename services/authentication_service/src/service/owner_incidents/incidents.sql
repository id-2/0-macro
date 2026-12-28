-- $1 window start, $2 row limit. Codes are closed values only.
WITH found AS (
    SELECT 'auth.signin' AS place, properties->>'reason' AS code, account_id,
           NULL::text AS user_id, NULL::uuid AS team_id, occurred_at AS at
    FROM owner_reporting_events
    WHERE kind = 'signin.refused' AND occurred_at >= $1 AND erased_at IS NULL
    UNION ALL
    SELECT 'mail.receive',
           lower(provider::text) || CASE WHEN needs_reauth THEN '_reauth' ELSE '_sync' END,
           NULL, rox_id, NULL, COALESCE(last_sync_error_at, updated_at)
    FROM email_links
    WHERE is_sync_active AND (needs_reauth OR last_sync_error_at IS NOT NULL)
    UNION ALL
    SELECT 'mail.send', 'failed', NULL, COALESCE(s.actor_id, l.rox_id), NULL, s.updated_at
    FROM email_scheduled_messages s JOIN email_links l ON l.id = s.link_id
    WHERE s.delivery_status = 'failed' AND s.updated_at >= $1
    UNION ALL
    SELECT 'calendar.sync', sync_status, NULL, owner_id, NULL, updated_at
    FROM calendar_accounts WHERE sync_status IN ('error', 'reauth_required')
    UNION ALL
    SELECT 'files.documents', "contentFailure", NULL, owner, NULL, "updatedAt" AT TIME ZONE 'UTC'
    FROM "Document"
    WHERE "contentFailure" IS NOT NULL AND "deletedAt" IS NULL
      AND "updatedAt" >= $1 AT TIME ZONE 'UTC'
    UNION ALL
    SELECT 'agents.sessions', 'failed', NULL, owner_id, NULL, modified_at
    FROM agent_session
    WHERE turn_state = 'failed' AND modified_at >= $1 AND NOT for_warming
    UNION ALL
    SELECT 'agents.routines', r.status, NULL, a.owner, NULL, COALESCE(r.finished_at, r.started_at)
    FROM scheduled_action_run r JOIN scheduled_action a ON a.id = r.action_id
    WHERE r.status = 'failed' AND r.started_at >= $1 AND NOT r.dry_run
    UNION ALL
    SELECT 'api.webhooks', d.status, NULL, COALESCE(w.owner_user_id, w.created_by_user_id), t.id,
           COALESCE(d.last_attempt_at, d.updated_at)
    FROM webhook_delivery d
    JOIN webhook w ON w.id = d.webhook_id
    LEFT JOIN team t ON t.id::text = w.workspace_id
    WHERE d.status IN ('permanently_failed', 'exhausted') AND d.created_at >= $1
    UNION ALL
    SELECT 'comms.whatsapp', 'failed', NULL, user_id, NULL, updated_at
    FROM whatsapp_send WHERE state = 'failed' AND created_at >= $1
    UNION ALL
    SELECT 'integrations.imports', source, NULL, user_id, NULL, updated_at
    FROM import_run WHERE status = 'failed' AND updated_at >= $1
    UNION ALL
    SELECT 'integrations.plugins', i.package_id, NULL, p.user_id, p.team_id, h.occurred_at
    FROM extension_health_reports h
    JOIN extension_installs i ON i.id = h.install_id
    JOIN extension_profiles p ON p.id = i.profile_id
    WHERE h.error_message IS NOT NULL AND h.occurred_at >= $1
), linked AS (
    SELECT f.place, f.code, COALESCE(f.account_id, l.account_id) AS account_id, f.team_id, f.at
    FROM found f LEFT JOIN account_user_links l ON l.user_profile_id = f.user_id
), grouped AS (
    SELECT place, code, account_id, team_id, COUNT(*) AS errors, MAX(at) AS last_at
    FROM linked GROUP BY place, code, account_id, team_id
    ORDER BY MAX(at) DESC, place, code LIMIT $2
)
SELECT g.place, g.code, g.account_id, h.normalized AS username, g.team_id, t.name AS team_name,
       g.errors, g.last_at
FROM grouped g
LEFT JOIN handles h ON h.account_id = g.account_id AND h.state = 'active'
LEFT JOIN team t ON t.id = g.team_id
ORDER BY g.last_at DESC, g.place, g.code

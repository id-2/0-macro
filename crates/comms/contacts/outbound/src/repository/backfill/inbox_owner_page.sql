-- One page of inbox owners in owner order (idx_email_links_rox_id), each
-- with their inboxes. Inboxes being disconnected are left out: their rows
-- would be removed with them, and so are providers this binary does not know.
SELECT
    l.rox_id AS owner,
    array_agg(l.id ORDER BY l.id) AS "link_ids!",
    array_agg(l.provider::text ORDER BY l.id) AS "providers!"
FROM email_links l
WHERE l.rox_id > $1
  AND l.deleting_at IS NULL
  AND l.disconnect_requested_at IS NULL
  AND l.provider IN ('GMAIL', 'OUTLOOK', 'IMAP')
GROUP BY l.rox_id
ORDER BY l.rox_id
LIMIT $2

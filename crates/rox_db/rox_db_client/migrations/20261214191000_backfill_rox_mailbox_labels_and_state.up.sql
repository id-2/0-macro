SET LOCAL lock_timeout = '1s';
SET LOCAL statement_timeout = '15s';

INSERT INTO email_settings (link_id)
SELECT id
FROM email_links
WHERE provider = 'ROX'
ON CONFLICT (link_id) DO NOTHING;

INSERT INTO email_labels (id, link_id, provider_label_id, name, type)
SELECT gen_random_uuid(), l.id, s.label, s.label, 'System'::email_label_type_enum
FROM email_links l
CROSS JOIN (
    VALUES
        ('INBOX'),
        ('SENT'),
        ('DRAFT'),
        ('TRASH'),
        ('SPAM'),
        ('UNREAD'),
        ('STARRED'),
        ('IMPORTANT')
) AS s(label)
WHERE l.provider = 'ROX'
ON CONFLICT (link_id, provider_label_id) DO NOTHING;

INSERT INTO rox_mailboxes (account_id, handle, state, inbound_ready, outbound_ready, updated_at)
SELECT DISTINCT ON (aul.account_id)
    aul.account_id,
    lower(split_part(l.email_address, '@', 1)),
    'outbound_ready',
    true,
    true,
    NOW()
FROM email_links l
JOIN LATERAL (
    SELECT account_id
    FROM account_user_links
    WHERE user_profile_id = l.rox_id
       OR (
           l.fusionauth_user_id ~ '^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$'
           AND rox_user_id = l.fusionauth_user_id::uuid
       )
    ORDER BY (user_profile_id = l.rox_id) DESC
    LIMIT 1
) aul ON true
WHERE l.provider = 'ROX'
  AND lower(l.email_address) LIKE '%@rox.one'
  AND length(split_part(l.email_address, '@', 1)) BETWEEN 1 AND 64
  AND NOT EXISTS (
      SELECT 1
      FROM rox_mailboxes rm
      WHERE rm.account_id = aul.account_id
         OR rm.handle = lower(split_part(l.email_address, '@', 1))
  )
ORDER BY aul.account_id, l.created_at ASC
ON CONFLICT DO NOTHING;

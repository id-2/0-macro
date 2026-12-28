INSERT INTO "Document" (id, name, owner, "fileType") VALUES
    ('d1000000-0000-0000-0000-000000000001', 'Notes',   'macro|owner@example.test', 'md'),
    ('d1000000-0000-0000-0000-000000000002', 'Task',    'macro|owner@example.test', 'md'),
    ('d1000000-0000-0000-0000-000000000003', 'Closed',  'macro|owner@example.test', 'md'),
    ('d1000000-0000-0000-0000-000000000004', 'Not its', 'macro|owner@example.test', 'md'),
    ('d1000000-0000-0000-0000-000000000005', 'Invoice', 'macro|owner@example.test', 'pdf'),
    ('d1000000-0000-0000-0000-000000000006', 'Theirs',  'macro|stranger@example.test', 'md'),
    ('d1000000-0000-0000-0000-000000000007', 'Picture', 'macro|owner@example.test', 'png');

INSERT INTO document_sub_type (document_id, sub_type)
SELECT 'd1000000-0000-0000-0000-00000000000' || task, 'task' FROM generate_series(2, 4) AS task;

INSERT INTO "DocumentText" ("documentId", content) VALUES
    ('d1000000-0000-0000-0000-000000000005', 'Total: 40');

INSERT INTO entity_properties (id, entity_id, entity_type, property_definition_id, values) VALUES
    (gen_random_uuid(), 'd1000000-0000-0000-0000-000000000002', 'TASK', '00000001-0000-0000-0000-000000000001',
     '{"type": "EntityReference", "value": [{"entity_type": "USER", "entity_id": "macro|agent@example.test"}]}'),
    (gen_random_uuid(), 'd1000000-0000-0000-0000-000000000003', 'TASK', '00000001-0000-0000-0000-000000000001',
     '{"type": "EntityReference", "value": [{"entity_type": "USER", "entity_id": "macro|agent@example.test"}]}'),
    (gen_random_uuid(), 'd1000000-0000-0000-0000-000000000003', 'TASK', '00000001-0000-0000-0000-000000000002',
     '{"type": "SelectOption", "value": ["00000001-0000-0000-0002-000000000004"]}'),
    (gen_random_uuid(), 'd1000000-0000-0000-0000-000000000004', 'TASK', '00000001-0000-0000-0000-000000000001',
     '{"type": "EntityReference", "value": [{"entity_type": "USER", "entity_id": "macro|stranger@example.test"}]}');

INSERT INTO email_links (id, rox_id, fusionauth_user_id, email_address, provider, is_primary)
SELECT 'a1000000-0000-0000-0000-000000000001', id, rox_user_id, email, 'GMAIL', true
FROM "User" WHERE id = 'macro|owner@example.test';
INSERT INTO email_threads (id, link_id) VALUES
    ('e1000000-0000-0000-0000-000000000001', 'a1000000-0000-0000-0000-000000000001');
INSERT INTO email_messages (id, thread_id, link_id, subject, body_text, has_attachments, internal_date_ts) VALUES
    ('f1000000-0000-0000-0000-000000000001', 'e1000000-0000-0000-0000-000000000001',
     'a1000000-0000-0000-0000-000000000001', 'Private subject', 'The body only', true, '2026-01-02T03:04:05Z');
INSERT INTO email_labels (id, link_id, provider_label_id, name) VALUES
    ('c1000000-0000-0000-0000-000000000001', 'a1000000-0000-0000-0000-000000000001', 'l1', 'Invoices');
INSERT INTO email_message_labels (message_id, label_id) VALUES
    ('f1000000-0000-0000-0000-000000000001', 'c1000000-0000-0000-0000-000000000001');
INSERT INTO email_attachments (id, message_id) VALUES
    ('b1000000-0000-0000-0000-000000000001', 'f1000000-0000-0000-0000-000000000001'),
    ('b1000000-0000-0000-0000-000000000002', 'f1000000-0000-0000-0000-000000000001');
INSERT INTO document_email (document_id, email_attachment_id) VALUES
    ('d1000000-0000-0000-0000-000000000005', 'b1000000-0000-0000-0000-000000000001');

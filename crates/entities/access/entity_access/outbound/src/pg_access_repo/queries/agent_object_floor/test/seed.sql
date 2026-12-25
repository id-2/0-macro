INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES
    ('a0000000-0000-0000-0000-0000000000f1', 'owner',    'owner@floor.test',              'cus_floor_owner'),
    ('a0000000-0000-0000-0000-0000000000f2', 'person',   'person@floor.test',             'cus_floor_person'),
    ('a0000000-0000-0000-0000-0000000000f3', 'helper-1', 'helper-1@agents.macro.invalid', 'cus_floor_helper_1'),
    ('a0000000-0000-0000-0000-0000000000f4', 'helper-2', 'helper-2@agents.macro.invalid', 'cus_floor_helper_2');

INSERT INTO "User" (id, email, rox_user_id) VALUES
    ('macro|owner@floor.test',              'owner@floor.test',              'a0000000-0000-0000-0000-0000000000f1'),
    ('macro|person@floor.test',             'person@floor.test',             'a0000000-0000-0000-0000-0000000000f2'),
    ('macro|helper-1@agents.macro.invalid', 'helper-1@agents.macro.invalid', 'a0000000-0000-0000-0000-0000000000f3'),
    ('macro|helper-2@agents.macro.invalid', 'helper-2@agents.macro.invalid', 'a0000000-0000-0000-0000-0000000000f4');

INSERT INTO "Document" (id, name, owner) VALUES
    ('d1000000-0000-0000-0000-000000000001', 'Document',  'macro|owner@floor.test'),
    ('d1000000-0000-0000-0000-000000000002', 'Task',      'macro|owner@floor.test'),
    ('d1000000-0000-0000-0000-000000000003', 'Attached',  'macro|owner@floor.test'),
    ('d1000000-0000-0000-0000-000000000004', 'Agent own', 'macro|helper-1@agents.macro.invalid'),
    ('floor-legacy',                         'Legacy',    'macro|owner@floor.test');

INSERT INTO document_sub_type (document_id, sub_type) VALUES
    ('d1000000-0000-0000-0000-000000000002', 'task');

INSERT INTO "SharePermission" (id, "linkShare", "linkShareAccessLevel") VALUES
    ('floor-legacy-share', 'PUBLIC', 'view');
INSERT INTO "DocumentPermission" ("documentId", "sharePermissionId") VALUES
    ('floor-legacy', 'floor-legacy-share');

INSERT INTO email_links (id, rox_id, fusionauth_user_id, email_address, provider, is_primary) VALUES
    ('a1000000-0000-0000-0000-000000000001', 'macro|owner@floor.test',
     'a0000000-0000-0000-0000-0000000000f1', 'owner@floor.test', 'GMAIL', true);

INSERT INTO email_threads (id, link_id) VALUES
    ('e1000000-0000-0000-0000-000000000001', 'a1000000-0000-0000-0000-000000000001'),
    ('e1000000-0000-0000-0000-000000000002', 'a1000000-0000-0000-0000-000000000001');

INSERT INTO email_messages (id, thread_id, link_id) VALUES
    ('f1000000-0000-0000-0000-000000000001', 'e1000000-0000-0000-0000-000000000001', 'a1000000-0000-0000-0000-000000000001'),
    ('f1000000-0000-0000-0000-000000000002', 'e1000000-0000-0000-0000-000000000001', 'a1000000-0000-0000-0000-000000000001');

INSERT INTO email_attachments (id, message_id) VALUES
    ('b1000000-0000-0000-0000-000000000001', 'f1000000-0000-0000-0000-000000000001');
INSERT INTO document_email (document_id, email_attachment_id) VALUES
    ('d1000000-0000-0000-0000-000000000003', 'b1000000-0000-0000-0000-000000000001');

INSERT INTO entity_access (entity_id, entity_type, source_id, source_type, access_level)
SELECT object.id, object.kind, viewer.id, 'user', 'view'
FROM (VALUES
    ('d1000000-0000-0000-0000-000000000001'::uuid, 'document'),
    ('d1000000-0000-0000-0000-000000000002'::uuid, 'document'),
    ('d1000000-0000-0000-0000-000000000003'::uuid, 'document'),
    ('e1000000-0000-0000-0000-000000000001'::uuid, 'email_thread'),
    ('e1000000-0000-0000-0000-000000000002'::uuid, 'email_thread')
) AS object(id, kind)
CROSS JOIN (VALUES
    ('macro|person@floor.test'),
    ('macro|helper-1@agents.macro.invalid'),
    ('macro|helper-2@agents.macro.invalid')
) AS viewer(id);

INSERT INTO entity_access (entity_id, entity_type, source_id, source_type, access_level) VALUES
    ('d1000000-0000-0000-0000-000000000004', 'document', 'macro|helper-1@agents.macro.invalid', 'user', 'owner');

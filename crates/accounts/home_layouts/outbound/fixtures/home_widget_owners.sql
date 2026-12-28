INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES
    ('dddddddd-dddd-dddd-dddd-ddddddddddd1'::uuid, 'first', 'first@example.com', 'cus_first'),
    ('dddddddd-dddd-dddd-dddd-ddddddddddd2'::uuid, 'second', 'second@example.com', 'cus_second');

INSERT INTO "User" (id, email, rox_user_id) VALUES
    ('macro|first@example.com', 'first@example.com', 'dddddddd-dddd-dddd-dddd-ddddddddddd1'::uuid),
    ('macro|second@example.com', 'second@example.com', 'dddddddd-dddd-dddd-dddd-ddddddddddd2'::uuid);

INSERT INTO team (id, name, owner_id) VALUES
    ('00000000-0000-0000-0000-000000000007'::uuid, 'Team', 'macro|first@example.com');

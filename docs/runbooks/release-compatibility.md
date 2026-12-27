# Release compatibility: order, rollback and held-back writes

For a release that takes a deployment from a build of about `34ad94474` to one
that holds the forty migrations up to the personal bots work. What an old and a
new version do when they meet, the order that follows, and what to run before
going back.

## Order

Each step needs the ones above it.

1. Back up the database and check that the backup restores.
2. Run the migrations. The old servers keep working on the new schema. New
   servers fail on the old one.
3. Create the `blocks` search index, and replace the whole `extensions/`
   directory together with document storage. The catalog signature uses a new
   key, so old and new files do not verify together.
4. Lexical service and the AI editing worker. The old ones do not know synced
   blocks.
5. Email, before authentication: new authentication calls `/dependents` and
   `/revoke`, which old email does not serve.
6. Document storage, authentication, the other services, search processing.
7. Agent harness: stop every old instance, then start the new one.
8. The web app, last. The new one asks for fields old servers do not have.

## Held back: new document blocks

`ENABLE_NEW_DOCUMENT_BLOCKS` is off. It hides the ways to add a synced block
(slash menu, pasting a block link) and whiteboard sections, arrows, images and
nested boards. Existing ones are read, shown and editable.

A tab still running the old build drops an update that holds a synced block,
and its next edit deletes the block and the text edits that came with it. It
also deletes a whiteboard element that arrived while the tab was open.
Raising `MARKDOWN_VERSION_COUNTER` would not help: every edit stamps the
version, so after a rollback the old build would refuse each document edited in
the new one.

Build the web app with `VITE_ENABLE_NEW_DOCUMENT_BLOCKS=true` once both hold:

- no tab runs the old build, for example after every client has reloaded;
- no rollback to the old build is planned.

## Roll back

Keep the migrated schema. Restore the database only when data is damaged:
everything written since the backup is lost.

1. Put the old web app back first.
2. Stop the new servers.
3. Count what the old servers would ignore:

   ```sql
   SELECT count(*) FILTER (WHERE block_reasons <> '{}') AS held_routines,
          count(*) FILTER (WHERE EXISTS (
            SELECT 1 FROM jsonb_path_query(task, '$.**.bot_id') step(bot)
            JOIN bots b ON b.id::text = lower(step.bot #>> '{}')
            WHERE b.personal AND b.deleted_at IS NULL)) AS personal_bot_routines,
          count(*) FILTER (WHERE jsonb_path_exists(task, '$.**.tools[*]')) AS tool_routines,
          (SELECT count(*) FROM agent_mailboxes
            WHERE revoked_at IS NOT NULL) AS revoked_addresses
   FROM scheduled_action
   WHERE enabled;
   ```

4. Run the preparation below with `psql -v ON_ERROR_STOP=1`. Without it psql
   exits with 0 after an error.
5. Start the old servers **without** their migration step. The old migrator
   stops at migrations it does not know.

The old scheduler looks only at `enabled`. Without the preparation it runs a
routine whose bot is paused, and a personal bot acts without asking. "Ask
first" is the default for everything outside the workspace, so a bot with no
row in `bot_action_modes` is guarded too. A routine whose steps name `tools`
fails each time.

The preparation therefore stops every enabled routine that runs a personal
bot, also one that worked before the release. They stay off until the new
version is back.

<!-- rollback-prepare -->
```sql
BEGIN;
-- Fails when it already ran, so a second run cannot lose the saved state.
CREATE TABLE rollback_held_routines AS
SELECT s.id
FROM scheduled_action s
WHERE s.enabled
  AND (s.block_reasons <> '{}'
    OR jsonb_path_exists(s.task, '$.**.tools[*]')
    -- Read from the steps: scheduled_action.bot_id is empty for a routine
    -- with several of them.
    OR EXISTS (SELECT 1
               FROM jsonb_path_query(s.task, '$.**.bot_id') step(bot)
               JOIN bots b ON b.id::text = lower(step.bot #>> '{}')
               WHERE b.personal AND b.deleted_at IS NULL));
UPDATE scheduled_action s SET enabled = false
FROM rollback_held_routines r WHERE r.id = s.id;
COMMIT;
```

Not covered: a revoked agent address accepts and sends mail again under the old
servers, and a bot answering in chat ignores its modes and daily limit. If the
counts are not zero, decide on those before step 5.

Saving a second personal bot under a handle its owner already uses fails on the
old servers: `bots_personal_handle_idx` refuses it. Nothing is saved.

A document whose saved views use a new layout (kanban, calendar and others), or
whose tag templates use a new column type, shows none of its saved views and
templates in the old web app. It is the same for the tags and properties of a
block that has a new column type. Nothing is lost: the old build cannot save
over them, and text edits keep them. They are back with the new version.

### Go forward again

Stop the old servers, start the new ones, then run this, also with
`ON_ERROR_STOP=1`:

<!-- rollback-restore -->
```sql
BEGIN;
UPDATE scheduled_action s SET enabled = true
FROM rollback_held_routines r WHERE r.id = s.id;
-- One name per cycle, so a second rollback can be undone too.
DO $$ BEGIN
  EXECUTE format('ALTER TABLE rollback_held_routines RENAME TO %I',
    'rollback_held_routines_' || to_char(clock_timestamp(), 'YYYYMMDDHH24MISS'));
END $$;
COMMIT;
```

An overdue routine runs soon after. A routine its owner switched off or
finished during the rollback comes back on, so compare the list first.

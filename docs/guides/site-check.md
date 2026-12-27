# Check a self-hosted site around a release

`rox_automation.site_check` answers one question at three moments: may this
release start, did it work, and did a rollback bring the site back. It extends
[Required verification](production-rox-one.md#11-required-verification), which
proves only that the public static files match. The check never deploys,
migrates, or changes access, and it reads only, unless a flag below says
otherwise. Reads still count as use: the services log them, and the browser
half opens Home as the signed-in person does.

## Prepare once

Keep these files outside the repository, readable only by the operator.

**Configuration**, for example `site-check.json`:

```json
{
  "origin": "https://app.rox.one",
  "psql": ["docker", "exec", "-i", "<postgres container>", "psql", "-U", "<user>", "-d", "<database>"],
  "authEnv": ["docker", "exec", "<authentication container>", "printenv"]
}
```

- `psql` is the command that reaches the site's database, without a password
  in it. Prefer a read-only database user; every query also runs in a
  `READ ONLY` transaction.
- `authEnv` prints one environment variable of the running authentication
  service. Only `ROX_OWNER_EMAILS`,
  `ROX_OWNER_ACCOUNT_ID` and `ROX_OWNER_PASSKEY_SHA256` (a hash) are read.
- `services` replaces the default list of gateway prefixes whose `/health` is
  checked. `ca` names a CA file for a local stack, whose proxy allows every
  origin on purpose; `cross-origin access` is then a warning.

**Session** of a test account, saved from a real sign-in. It is as good as the
account's password: never paste it, commit it, or keep it after the release.

```sh
umask 077
\cd apps/web
bunx playwright open --save-storage="$SITE_CHECK_SESSION" "$SITE_CHECK_URL/app"
```

Sign in, wait for Home, and close the window. The access token is short-lived;
when the check reports an expired session, save it again. Do not write the file
by hand: a local stack's proxy adds the instance name to the cookie name, and a
cookie under its usual name is refused with 401.

## Before the release

`--source` is a clean checkout of the version about to go live. After the
release the check refuses a source whose commit is not `--expect`.

```sh
export PYTHONPATH=tooling/rox-automation
python3 -m rox_automation.site_check before --config site-check.json \
  --source "$ROX_RELEASE_SOURCE" --session "$SITE_CHECK_SESSION" \
  --owner-account "<owner account id>" --report before.json
```

All of these have to be true:

1. The verdict is `READY`, or `INVESTIGATE` where every listed failure is one
   that this release is meant to fix.
2. `migrations`: nothing half-applied, changed or unknown. The line lists what
   the release will apply; someone has confirmed that the previous services
   work with the newer schema, because a rollback does not undo migrations.
3. `database indexes`: none is half-built. An interrupted migration can leave
   one behind, and running the migrations again then reports success.
4. `extension catalog signature` is valid for longer than the release will
   live. Once expired, every extension disappears;
   [renew it](../runbooks/extensions-catalog-signing.md) first.
5. `owner access` passes (next section).
6. A database backup exists and its restore was tried. The check cannot see
   this.
7. `before.json` is kept. A rollback is checked against the version in it.

### The owner keeps access

The stricter owner rule admits an account only when its sign-in address is
confirmed, and a grant without an account id no longer matches an
`@rox.one` handle. The `owner access` line applies the rule that is live now
and the stricter one to the same database and names each account that would
drop out. After a release the same line applies the stricter rule, and after a
rollback the older one. Pass the same `--owner-account` each time.

- **The owner's account is refused:** do not release. In the owner console,
  while access still works, grant the account again so that the grant carries
  its account id ([runbook](../runbooks/rox-owner-admin.md)), then repeat the
  check. Do not edit the table by hand.
- **No owner has a usable passkey:** do not release until an owner has added
  one to their account: commands in the owner console need it. For the account
  in `ROX_OWNER_ACCOUNT_ID` only the passkey pinned by
  `ROX_OWNER_PASSKEY_SHA256` counts, when that is set.
- **Another account drops out:** decide whether it should, before the release.

After the release the owner opens the owner console once. The check does not,
because opening it writes to the owner audit journal.

## After the release

```sh
SITE_CHECK_REPORT="$PWD/browser.json" bunx playwright test \
  -c apps/web/tests/site-check/playwright.config.ts   # needs SITE_CHECK_URL and SITE_CHECK_SESSION

python3 -m rox_automation.site_check release --config site-check.json \
  --source "$ROX_RELEASE_SOURCE" --expect "$ROX_RELEASE_SHA" \
  --baseline before.json --session "$SITE_CHECK_SESSION" \
  --browser-report browser.json --report after.json
```

The browser half is not optional: an app that crashes on start still answers
every request correctly. Without its report, or with one about another version
than the live one, the verdict is `INCOMPLETE`.

These flags write to the test account, so use them only when that is agreed.
Pass the same ones to `before`: a write that already failed there is then
reported as known, instead of asking for a rollback.

| Flag | What it leaves |
| --- | --- |
| `--write` | Creates, saves, reads back and permanently deletes one document and one Drive file. A failed cleanup names the id. |
| `--agent-run` | Runs one short agent turn, which costs money, and deletes the session. |
| `--sign-in-code` | Emails a sign-in code to the session's own account, never to another address, which could create an account. |
| `SITE_CHECK_WRITES=1` (browser) | Types into one new document, reloads it, and deletes it. |

## After a rollback

Older services can start work that a newer version had paused, such as routines.
Follow that release's rollback steps before they start, and do not run the older
version's migrations. Then repeat the browser half and compare with the state
before the release. `--source` is now a checkout of the version that was
restored.

```sh
python3 -m rox_automation.site_check rollback --config site-check.json \
  --source "$PREVIOUS_SOURCE" --baseline before.json \
  --session "$SITE_CHECK_SESSION" --browser-report browser.json --report restored.json
```

A database ahead of the restored version is a warning here, not a failure.

## Which failure means roll back

| Exit | Verdict | Do |
| --- | --- | --- |
| 0 | `READY` / `WORKS` | Go on. |
| 1 | `DO NOT RELEASE` / `ROLL BACK` / `ROLLBACK DID NOT RESTORE` | Stop; roll back; or keep the site closed and investigate. |
| 2 | `INCOMPLETE` | Nothing failed, but the named checks did not run. Run them before calling it done. |
| 3 | `INVESTIGATE` | A person decides; see the table below. |
| 4 | usage or configuration error | Fix the command. |

| Failed line | After a release |
| --- | --- |
| `service …`, `served version`, `app files` | Roll back. |
| `cross-origin access` | Roll back: an unknown site may read signed-in answers, or the native apps are locked out. |
| `session` | Roll back: an unexpired session is refused. An expired one is `blocked`, not failed. |
| `home data`, `drive list`, `mail accounts`, `browser` | Roll back. |
| `document …`, `drive upload`, `drive file` | Roll back: saved work may be lost. |
| `sign-in code` | Roll back at once if the code is returned in the answer: anyone could sign in as anyone. |
| `migrations` | Roll back the services. Never edit an applied migration or the ledger. |
| `database indexes` | Investigate: build the named index again. |
| `owner access` | Investigate: nobody, or not the named account, is an owner, or no owner has a passkey. Repair access; a rollback does not. |
| `extension catalog`, `extension catalog signature` | Investigate. Each version ships its own signed catalog with its own expiry dates, so read the restored version's result before relying on it. |
| `agent start`, `agent run` | Investigate; a provider outage looks the same. |
| `… cleanup` | Delete the named item by hand. |

A failure that `before.json` already lists is marked and only asks for an
investigation, since a rollback would bring it back.

## What it does not cover

Which version each backend service runs: `served version` reads the web app's
manifest only, and services name no version. Compare the running images by hand.
Delivery of the sign-in email, passkeys, receiving and sending mail, native
apps, calls, and payments. `mail accounts` proves that the mail service reads
its database, not that a mailbox synchronizes.

## Test the check itself

```sh
PYTHONPATH=tooling/rox-automation python3 -m unittest discover \
  -s tooling/rox-automation/tests -p 'test_site_check.py'
```

`SITE_CHECK_TEST_PSQL='["psql", "postgres://…/scratch"]'` adds the queries
against a migrated scratch database; they roll back what they insert.

# Passwords vault: admission after the rollout

Status: implemented in `crates/passwords`. Open defects are listed at the end.

The Passwords vault is a permanent surface for every signed-in person. No
feature flag admits or refuses a person any more. This document records what
decides an answer now, in which order, and what is still open.

See also [`passwords.md`](passwords.md) for the vault architecture and the
[browser walkthrough](../agent-guide/passwords.md) for the web surface.

## What changed

- Admission of a person no longer reads the retired human rollout flag. Its old
  PostHog key has no reader in Rust or in the web app and can be archived.
  Turning it off stops nothing.
- `Availability` keeps one check, `require_provider()`. A failed flag load can
  no longer answer a person with `503`, and a missing key can no longer answer
  `404`.
- The agent surface reads only `enable-agent-vault`, from the agent's own flag
  snapshot, and fails closed: off, missing, or a failed load all mean disabled.
  It no longer needs the retired key. Composition still wires `NoAgents`, so
  every agent call answers `403 invalid_agent` until a real agent directory is
  wired.
- `GET /passwords/teams` reads the account kind and its memberships only. It
  does not check the provider, takes no lease, and writes nothing. An account
  without a team gets `200 []` on a deployment without secret storage, so "no
  team" never reads as a storage failure.
- `DELETE` of an item the caller cannot view answers like a missing item
  (`204`, nothing deleted). It used to answer `403`, which confirmed that the
  item exists.
- A create whose `operationId` is held by another member's record or staged
  create answers `409 version_conflict`, the same as the caller's own retired
  id. It used to answer `403`, which said the id belongs to someone else.

Nothing else moved: the session-only credential, the CSRF header
(`X-Rox-Passwords`, legacy `X-Macro-Passwords`), `Cache-Control: private,
no-store`, the human-account rule, current team membership, grants, the
administrator policy, version and revision guards, and the rechecks after
provider I/O.

## Stopping the vault in an emergency

No remote switch stops the vault for people. Removing the provider
configuration makes every route that names a team answer
`503 vault_unavailable` before any repository or provider work. The agent
surface keeps its own switch, `enable-agent-vault`.

## Order of checks

Routes that name a team (`/passwords/teams/{team}/...`):

1. `Cache-Control: private, no-store` on every answer.
2. CSRF header on mutations: `403`, empty body.
3. Credential: `401` when missing or invalid. Internal and bot credentials
   answer `403`.
4. Session origin: any credential that is not a browser session answers
   `403 forbidden`.
5. Provider configuration: `503 vault_unavailable`, before any repository work.
6. Human account: an agent account answers `403 forbidden`.
7. Current membership of `{team}`, closed vaults excluded: otherwise
   `404 not_found`.
8. Team lease on writes and disclosures: `409 vault_busy`. Membership is
   checked again after the lease.
9. Item access (creator, user grant, team grant, or team administrator):
   otherwise `404 not_found`.
10. Manage right on share and delete: `403 forbidden`, only for a caller who
    can view the item.
11. Version and revision guards: `409 version_conflict`.
12. Provider I/O: any failure answers `503 vault_unavailable`. Access is
    rechecked after a provider read.

`GET /passwords/teams` runs steps 1, 3, 4, and 6, then lists memberships.

Steps 5 and 6 depend on the deployment and the caller, never on an id. From
step 7 on, an id that does not exist and an id the caller cannot see get the
same status and the same body.

## What the web app shows

The web app asks the authentication service for the account's team before it
calls the vault. Without a team it sends no Passwords request.

| Condition | State |
| --- | --- |
| Team query or list pending | Loading skeleton |
| Account has no team | No-team panel with "Create a team" and a link to team settings |
| `404` or `403` on the item list | "No vault to open", with retry and a link to team settings |
| `503` with `vault_unavailable` | "Passwords storage is unavailable", with retry |
| No answer from the service, or 502/503/504 without `vault_unavailable` | "Can't reach Rox. Check your connection.", with retry |
| Any other failed first load (or team query failed on initial load) | "Could not load Passwords", with retry |
| Empty list | The vault's own empty state |

`/passwords` never redirects, and the sidebar and mobile dock entries do not
depend on a team or on a flag. Team membership decides which data loads, not
whether the entry exists.

## Open defects

- No re-authentication step exists before reveal, copy, or share. The vault
  relies on the live browser session alone.
- A create with a free id answers `200` and a create with a taken id answers
  `409`. A member who already holds the id of an item hidden from them can
  learn that it still exists. The client chooses item ids today; closing this
  needs server-chosen ids and a change to the create contract.
- `password_write_intents` is unique on `operation_id` alone. An `operationId`
  already used in another team, or for another item of the same team, answers
  `409`, which says the id exists somewhere. The fix makes the key
  `(team_id, operation_id, item_id)` in two deploys: add the wider unique
  index and scope the four queries first, drop the narrow key after the
  rollback window of that deploy has closed.
- Staging refuses an `operationId` equal to a TOTP enrollment key of the same
  team with `409`, and the reverse for agents. Both stay inside one team.

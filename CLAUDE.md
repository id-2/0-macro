# Repository guide for coding agents

Rox is a document and collaboration app (Rust backend, SolidJS/Tauri web
frontend). `AGENTS.md` symlinks to `CLAUDE.md`; edit `CLAUDE.md` only.

## Start here

1. Read [CODING.md](CODING.md), [Rox branching & sync rule](.agents/rules/rox-branching-and-sync.md),
   then the affected subtree's `AGENTS.md` and task-relevant guides below.
2. Explore the code and callers you will change before editing.
3. Rules in `.agents/rules/` load by path; prefer them over older code. Real
   files live in `.agents/` (tool dirs symlink).

## Repository map

| Path | Contents |
| --- | --- |
| `apps/web/` | Web & Tauri app ([web guide](apps/web/AGENTS.md)). Other apps/packages live under `apps/`, `packages/`. |
| `services/`, `crates/` | Services/workers and hexagonal backend crates (`crates/<group>[/<subgroup>]/<name>/{core,inbound,outbound,cli}`, [index](crates/AGENTS.md)); migrations in `crates/rox_db/rox_db_client/migrations/`. |
| `packages/{muppet,teammate,starter-agent}/` | Hosted agent teammate runtime (`docs/design/agent-teammates.md`). |
| `infra/`, `tooling/` | Pulumi/local infra, dev scripts, `tooling/rox_rebrand/`, `tooling/rox_sync/`. |
| `checks/`, `rules/ast-grep/` | Python repo checks (`python3 checks/run.py`) and ast-grep rules (`just check`). |
| `.agents/{rules,skills,agents,templates}/` | Path-scoped rules, task skills, subagents (`auditor`, `browser-verifier`, `db-reviewer`, `prior-art`), templates. |
| `postmortems/`, `docs/` | Postmortems ([format](postmortems/README.md)), [branch map](docs/rox-branching.md), [24h autosync spec](docs/rox-autosync/spec.md), guides ([index](docs/README.md)). |

## Read when relevant

- **Backend & DB:** [Rust dev](docs/development/rust.md) · [Database dev](docs/development/database.md) · [New service](docs/guides/new-service.md) · [Rust CLI](docs/development/cli.md) · Skills: `database-core`, `collab-surface-core`, `review`, `instrumentation`
- **Frontend & Mobile:** [Web guide](apps/web/AGENTS.md) · [Web testing rule](.agents/rules/web/testing.md) · [iOS releases](apps/web/docs/ios-releases.md) · [Android dev](docs/development/android.md) · [Email renderer](packages/email-renderer/README.md) · Skills: `writing-typescript-unit-tests`, `perf-investigation`
- **Local, Cloud & Browser:** [Running locally](docs/development/running-locally.md) · [Cursor Cloud](docs/development/cursor-cloud.md) · [App agent guide](docs/agent-guide/README.md) · [MCP servers](docs/development/mcp-servers.md) · Skills: `local-preview`, `agent-session-analysis`
- **Feature flags:** add to `feature-flags.json` and PostHog; PostHog may have more (`feature-flags` skill)
- **CI, SDK & Infra:** [PR CI](docs/development/ci.md) (`run-ci` skill) · [SDK rule](.agents/rules/sdk.md) (`add-sdk-endpoint` skill) · [SDK release](packages/sdk/RELEASING.md) (`release-sdk` skill) · [Infrastructure](docs/development/infrastructure.md)

## Rules

**Branches, backups, rebrand & 24h sync**

- Work in linked worktrees on dedicated task branches (`feat/*`, `fix/*`,
  `chore/*`) cut from `main` or `rox/workspace-YYYY-MM-DD`; merge into `main`
  via Pull Request only. Never delete or mutate `backup/*` or `archive/*`.
- Run programmatic rebrand via `python3 tooling/rox_rebrand/apply.py` (`--check`
  and `bash scripts/check-old-brand.sh` must exit `0`); never modify applied SQL
  migrations. Daily upstream sync opens PRs from `sync/upstream-YYYY-MM-DD`
  ([rule](.agents/rules/rox-branching-and-sync.md)).

**Working with the user**

- Do only what was asked; questions get answers, not edits. Be brief (no essays
  or time estimates). Disagree when wrong; no flattery.
- Commit small logical chunks on a feature branch without asking (never `main`);
  push or open a PR only when asked. Once authorized, finish in-scope review
  fixes and follow-up pushes without per-fix confirmation.
- Keep one feature's work, validation, and preview on one branch/worktree.
- For UI work, ask about mobile behavior unless obvious; ground proposals in
  existing Rox screens and design system. Keep standalone prototypes outside repo.
- Before fixing a bug, run `prior-art` and cite it in the `postmortems/` file
  every `fix(...)` PR must add (`postmortem` skill).

**Environment & privacy**

- Never touch production, deploy (`pulumi up`, `wrangler deploy`, workflow
  dispatch), or wipe stack volumes/databases without explicit approval.
- Never create private Cargo target dirs under `~/.cache`; clean large temp files.
- Never commit or paste secrets or customer PII. PR titles/bodies, commits,
<<<<<<< HEAD
  comments, and docs describe only code — never name people, customers,
  companies, products, places, or support channels/tickets (`git` skill Privacy).
- Never `git stash`. Use `\cd` instead of `cd`. Verify memory against code.
||||||| 969dd62ca1
  review replies, comments, and docs describe only code — never name people,
  customers, companies, products, places, or support channels/tickets (`git`
  skill Privacy section; enforced by `PR Privacy Check`).
- Never `git stash` (shared across sessions). Use `\cd` instead of `cd`. Treat
  hosted dev data as real; `.cursor/*.sh` is Cursor Cloud only. Verify memory
  against code.
=======
  review replies, comments, and docs describe only code — never name people,
  customers, companies, products, places, or support channels/tickets (`git`
  skill Privacy section; enforced by `PR Privacy Check`).
- Never `git stash`; use `\cd` not `cd`; verify memory against code. Treat
  hosted dev data as real (`.cursor/*.sh` is Cursor Cloud only). Build/check/test
  only via `just` recipes (`just rust-test -p <pkg>`, [all](docs/development/rust.md#build-check-and-test)),
  never raw `cargo`/`bun`.
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b

## Before handing off

- Follow the `git` skill (Conventional Commit titles, Why/What PR bodies, no
  test plan). Open PRs ready for review (not draft).
- Run `review` before every push (DB/cache reviews when touching SQL, migrations,
  or cache queries) and `audit` (via `auditor`) before saying work is done.
<<<<<<< HEAD
- Test affected packages/services locally (no root `just test`; see
  [Main tests](docs/development/ci.md#main-tests)). Run `just check` (`just
  check full` adds tsc/clippy; `just rust-check` checks workspace Rust).
- Leave browser checks/screenshots to the user when requested; stop
  verification-only browsers/stacks. Report tested items and blocked checks.
- Update stale docs (`AGENTS.md`, `docs/`, [app agent guide](docs/agent-guide/README.md),
||||||| 969dd62ca1
- Test affected packages/services locally (no root `just test`; PR CI skips web,
  workspace Rust, functional, and browser suites — those run on `main`, see
  [Main tests](docs/development/ci.md#main-tests)). Run `just check` (`just
  check full` adds tsc/clippy; `just rust-check` checks workspace Rust).
- Add the `run-ci` label deliberately (`run-ci` skill) at checkpoints or when
  done — never after every push. A PR is done only when `CI gate` passes on its
  latest commit.
- Leave browser checks/screenshots to the user when requested; keep requested
  previews running and stop verification-only browsers/stacks. Report what you
  tested and any blocked checks.
- Update stale docs (touched `AGENTS.md`, `docs/`, [app agent guide](docs/agent-guide/README.md),
=======
- Test affected packages/services locally (PR CI skips web, workspace Rust,
  functional, and browser suites; [`main` runs them](docs/development/ci.md#main-tests)). Run `just check` (`full`
  adds tsc/clippy).
- Add the `run-ci` label deliberately (`run-ci` skill) at checkpoints or when
  done — never after every push. A PR is done only when `CI gate` passes on its
  latest commit.
- Leave browser checks/screenshots to the user when requested; keep requested
  previews running and stop verification-only browsers/stacks. Report what you
  tested and any blocked checks.
- Update stale docs (touched `AGENTS.md`, `docs/`, [app agent guide](docs/agent-guide/README.md),
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
  READMEs, rules, skills) in the same change.

## Keeping guidance current

Update guidance in the narrowest single place (tell the user in one line):

- Cross-cutting guardrails → this file; universal code → `CODING.md`;
  path-scoped conventions → `.agents/rules/<area>/` ([template](.agents/templates/rule.md));
  mechanical checks → `rules/ast-grep/`, `checks/`, or a lint;
  directory gotchas → `<dir>/AGENTS.md` (`ln -s AGENTS.md CLAUDE.md`, [template](.agents/templates/AGENTS.md));
  workflows → `.agents/skills/`; architecture → `docs/{guides,architecture}/`.
- `agents_md_guardrails.py` (in `checks/`) enforces their links, symlinks
  and size budgets.

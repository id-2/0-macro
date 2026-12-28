---
pr: 99
title: "fix(kb): bound clipped pages, scheduled rules and attached skills"
date: 2026-12-27
area: "kb"
crates:
  - "kb_capture"
  - "kb_core"
  - "kb_outbound"
  - "skills_registry_outbound"
paths:
  - "crates/documents/kb_capture/src/clipper.rs"
  - "crates/documents/kb/core/src/service.rs"
  - "crates/documents/kb/core/src/models.rs"
  - "crates/documents/kb/outbound/src/pg_kb_repo/smart_rules.rs"
  - "crates/ai/skills_registry/outbound/src/pg_skills_repo.rs"
severity: user-facing
source: written
---

# fix(kb): bound clipped pages, scheduled rules and attached skills

## Symptom

Four faults in the knowledge base and the skill registry:

- Clipping a page, or reading a feed entry, with tens of thousands of nested
  elements overflowed the stack, which ends the whole server process.
- Anyone who could edit a shared database could change what another person's
  scheduled Smart Rule did, and it kept running with that person's access.
- When a Smart Rule failed on a new record or a new tag, the request failed
  although the record was saved. Trying again saved a second copy.
- An agent, a routine or an open session kept using a team skill after its
  owner had left the team, and the owner could read the text.

## Root cause

The page renderer recursed once per open element and the page decides how many
there are; choosing the main article also read every nested article again. The
guard on changing a rule asked whether the rule starts routines,
but a scheduled rule runs as its creator with any action. Rules ran after the
save with their error passed to the caller. The query for attached skills
checked access when a skill was attached and not when it was used.

## Fix

Pages are parsed within the limits that email bodies already had (depth, number
of nodes); what follows a passed limit is left out of the clipping. Only a
rule's creator may switch on or change a rule that starts routines or runs on a
schedule; an editor may still rename it, switch it off or delete it. A rule
that fails on a saved record is logged as an error. A team's skill is used only
while the person is in the team, whether attached or loaded in a session. A
personal skill that a colleague attached to a shared agent keeps working.

## How it was found

Code review of the merged knowledge base and skill pull requests.

## Prevention

Tests clip pages nested 100,000 levels deep within a time limit, change a scheduled rule as another
editor, save a record while its rules fail, and use a team skill after leaving
the team. Access is checked where stored configuration is used, not only where
it is saved.

## Prior art

- Rules that start routines were limited to their creator:
  [#284](https://github.com/id-2/0-macro/pull/284).
- A form with too many nested levels is refused before it is walked:
  [#7617](https://github.com/macro-inc/macro/pull/7617).

# Agent skills

A skill is markdown instructions an agent follows, kept in the skills
registry (`crates/ai/skills_registry`): system starter skills, personal, team
and extension skills, each with immutable revisions whose SHA-256 digest is
checked before a runtime reads them. Drive skill documents (sub type `skill`)
are imported into the registry under their document id the first time their
owner's skills are listed. Built-in system skills (`crates/ai/code_mode/system_skills`)
are seeded as starter skills with their existing ids, and are never routed. A system skill can instead come with
an SDK area's guide (`agent_code_mode`'s `attached_skill`): Compose Routines
follows the routines guide wherever code mode hands that guide out, so a
session asked for a routine has it without looking; hosts without code get its
routine-tools form.

## Descriptions

Every skill has a one-line description saying when to use it ("Use when …;
not …"), stored in `skill_description` (one row per skill document, at most
300 characters) and validated by `documents_core::skill_description`.

- Creating a skill requires one: `POST /documents/create_skill`, the
  `CreateSkill` tool, `macro.documents.createSkill({description})` and the
  skill composer all reject a blank, multi-line, long or non-"Use when" line
  before creating anything.
- `GET`/`PUT /documents/{id}/skill_description` read and change it (View and
  Edit access); the web app edits it under an open skill's title.
- Skills made before descriptions existed have no row and route on their
  name alone, at a higher bar (below).

## Loading skills a request needs

Behind the `auto-skills` PostHog flag, `agent_inmem` routes each
conversation turn before it runs, in the same join as memory and SDK docs:

```
turn ─┬─ memory, SDK docs, auto model ...
      └─ skills_core::selection::select_skills
           list ≤256 of the user's enabled registry skills, newest first,
             with descriptions; skip ones this session loaded or the request @mentions
           ceil(n/32) parallel Jev calls (≤8): "Would skill X help? <description>"
           1 s deadline; a late or failed call loses only its own skills, and
             when none answers nothing loads and the turn runs as usual
           load ≥0.8 (≥0.95 without a description), at most 2, most relevant first
           read bodies through the registry, digest-verified, 1 s
      ▼
  skill_session_journal records (request number, skill, revision) per session;
    the turn reads back the newest 8 routed skills still switched on
  inject: each skill's <loaded_skills> block is appended to the user message
          that loaded it, in the model's copy of the conversation only
```

Keeping a skill on the request that loaded it, at the revision it was loaded
with, keeps every earlier turn's text identical, so the prompt cache holds,
and the skill stays in effect for the rest of the session without routing
again, across restarts. Switching a skill off removes it from the next turn.

`agent.skill_selection` records `candidates`, `loaded` and `suggested` skill
ids, `top_score`, `bytes` and `selection_status`; never names or request text.

`route_evaluation` in `crates/ai/sessions/agent_inmem/core/src/skill_routing/eval.rs`
(ignored; needs `TYPESAFE_API_KEY`) routes 20 prompts over a fixture skill
set through the real Jev and prints the hit rate at several thresholds.

## Bound skills

A binding pins a skill revision and its digest to a custom agent, a routine
or a teammate. A custom agent's session adds its bound skills to its prompt
on every turn; a routine's agent step resolves its bindings when the step
runs and passes them as the session's instructions. A skill whose content no
longer matches its pinned digest is left out.

A teammate loads the personal and team skills its own account has switched
on as Agent Skills (`state/run/pi/registry-skills`), refreshed at most every
five minutes; it does not yet read bindings that target it.

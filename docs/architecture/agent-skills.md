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

## Which skills a bot may use

A user's bot uses its owner's skills, except those turned off for it. The
`bot_skill_set` table holds one row per bot and skill (`bot_id`, `skill_id`,
`enabled`, `updated_at`), by the skill's registry id, which its revisions share
and an imported Drive skill keeps from its document; a skill with no row works
for the bot as it does for its owner. System and extension skills can be turned
off too. A registry binding cannot say this: it pins a skill *to* an agent, and
an agent without one still uses every skill of its owner.

Two services apply the set, each through its `for_bot`:

- `SkillServiceImpl`: automatic loading, `ListSkills`, `SearchSkills`,
  `ReadSkill`, and `GET /skills` and `GET /skills/{id}` behind the SDK.
- `SkillsRegistryServiceImpl`: the `skills_*` tools and `/skills/v1`, by id or
  slug, including loading a skill into a session and copying it; what a session
  loaded earlier; and the skills bound to the bot or to a routine it runs.

Reading a skill that is off is refused; it is left out of everything else, so a
skill loaded earlier stops being sent from the next turn, and one that is bound
stays bound but is not sent. When the set cannot be read, the bot gets no
skills. The bot is the session's own (`ToolServiceContext::with_actor`) or the
one the caller's credential is signed for, never a request argument.

A Drive skill is also a document, so a personal bot could open one by its id. Its
owner's action modes refuse that (`ActionModes::with_turned_off_skills`): a read
that names a skill turned off for the bot, by a tool of its session or a request
of its code to document storage, answers `skill_turned_off`. Search results and
listings may still show such a document. Other agents' document access does not
go by their set.

- `GET /bots/{bot_id}/skills` lists what the owner turned on or off.
- `PUT /bots/{bot_id}/skills/{skill_id}` with `{"enabled": bool}` changes one.
  A program (`is_program_run`, or a bot's or harness's credential) may only
  turn a skill off; turning one on is refused with `enable_needs_owner`.

Both answer 404 unless `bots.owner_user_id` is the caller, so team bots have
no set.

## Loading skills a request needs

Behind the `auto-skills` PostHog flag, `agent_inmem` routes each
conversation turn before it runs, in the same join as memory and SDK docs:

```
turn ─┬─ memory, SDK docs, auto model ...
      └─ skills_core::selection::select_skills
           list ≤256 of the user's enabled registry skills, newest first,
             with descriptions, without those turned off for the bot; skip ones
             this session loaded or the request @mentions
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

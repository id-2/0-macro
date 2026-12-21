# Agent skills

A skill is a markdown document (sub type `skill`) of instructions an agent
follows. Built-in system skills (`crates/ai/code_mode/system_skills`) work the same way but
have no document, and are never routed. A system skill can instead come with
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
`enabled`, `updated_at`); a skill with no row works for the bot as it does for
its owner. Built-in and extension skills can be turned off too.

`SkillServiceImpl::for_bot` applies the set to every use: automatic loading,
`ListSkills`, `SearchSkills`, `ReadSkill`, and `GET /skills` and
`GET /skills/{id}` behind the SDK. Reading a skill that is off is refused
(`skill_turned_off`). A skill the session loaded earlier stops being sent from
the next turn after it is turned off. When the set cannot be read, the bot gets
no skills. The bot is the session's own (`ToolServiceContext::with_actor`) or
the one the caller's credential is signed for, never a request argument.

A skill is a document, so a personal bot could also open one by its id. Its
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
           list ≤256 of the user's skills (soup, access-checked), newest first,
             with descriptions, without those turned off for the bot; skip ones this session loaded or the request @mentions
           ceil(n/32) parallel Jev calls (≤8): "Would skill X help? <description>"
           1 s deadline; a late or failed call loses only its own skills, and
             when none answers nothing loads and the turn runs as usual
           load ≥0.8 (≥0.95 without a description), at most 2, most relevant first
           read bodies through ReadSkill's access check, 1 s
      ▼
  SessionSkills remembers (request number, skill) per session (≤8, in memory)
  inject: each skill's <loaded_skills> block is appended to the user message
          that loaded it, in the model's copy of the conversation only
```

Keeping a skill on the request that loaded it keeps every earlier turn's
text identical, so the prompt cache holds, and the skill stays in effect for
the rest of the session without routing again. After a restart a session
routes again from its next message.

`agent.skill_selection` records `candidates`, `loaded` and `suggested` skill
ids, `top_score`, `bytes` and `selection_status`; never names or request text.

`route_evaluation` in `crates/ai/sessions/agent_inmem/core/src/skill_routing/eval.rs`
(ignored; needs `TYPESAFE_API_KEY`) routes 20 prompts over a fixture skill
set through the real Jev and prints the hit rate at several thresholds.

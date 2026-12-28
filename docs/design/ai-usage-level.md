# AI usage level

Status: proposed (2026-12-28). Nothing here is built. The rules were checked
on synthetic rows only; every threshold is an untested hypothesis.

A person sees how far their use of AI in Rox has gone, the records that show
it, and one next step. The level is computed by fixed rules from metadata Rox
already stores. No model is called and no prompt or reply is read.

## Levels

The window is 28 days, and days follow the person's time zone. A level is a
lower bound: work with AI outside Rox is not visible.

| Level | Counted | Confirmed at |
| --- | --- | --- |
| 1 Ask | The person's own prompts | 10 prompts on 5 days |
| 2 Delegate | Sessions where the agent changed a Rox object or opened a pull request | 3 sessions on 3 days |
| 3 Equip | Sessions and runs that loaded a personal or team skill | 3 on 3 days |
| 4 Automate | Completed scheduled or event runs of the person's routines | 4 runs, first and last at least 7 days apart |

- The highest confirmed level is shown. An unconfirmed level below it is
  listed and is not an error.
- Levels 3 and 4 count only on top of a confirmed level 2. Otherwise one
  routine turned on from a template would give the top level.
- Failed runs don't lower the level; they change the recommendation.
- Tokens, cost and prompts past the threshold never raise the level.

There is no level for parallel agents: a model can start subagents by itself,
so they say nothing about the person's choice.

## Sources

| Fact | Table | Limit |
| --- | --- | --- |
| Prompts | `agent_session_log` (`method` = `session/prompt`), `ChatMessage` | The log has the user but not the `PrompterKind`, so a program using the person's access looks like the person |
| Agent changes | `activity_events.agent_session_id`, `agent_session_pull_request` with `source = 'agent'` | Work that leaves neither is not seen |
| Outcome | the latest `review` in `agent_result_evidence_event`, else `github_pull_request.status` | Code only; documents and tasks record no outcome |
| Skills | `skill_session_journal` joined to `skills.scope_kind` | Written by the in-process agent and the load API only |
| Runs | `scheduled_action_run` | `completed` means finished, not useful |

Traps:

- `agent_session.source = 'user'` is not enough to find a person's session.
  Suggestion generation and routine drafts are stored that way with
  `visibility = 'hidden'`. Apply `AgentSession::is_background()`, and keep
  hidden sessions that came from a message or thread.
- Leave out `for_warming` sessions, child sessions, dry runs and runs whose
  `run_key` starts with `manual:` or `plan:`.
- System skills are routed automatically; count personal and team ones only.
- `ai_usage.user_prompt_tokens`, `tool_calls_count`, `skill_names` and their
  neighbours exist in the schema, but nothing writes them.
- Deleting a session removes its log, so past activity can be undercounted.

The level does not read `ai_usage`. A prompt here is something a person sent;
a request in the usage reports is a model call. Keep the two names apart.

## Result

The result is one of five states:

| State | When | Shown |
| --- | --- | --- |
| `assessed` | A level is confirmed | Level, evidence, next step |
| `not_enough_data` | Some records, no confirmed level | What is missing for each level, no number |
| `no_data` | No records | A first step |
| `unavailable` | No records found and a source could not be read | That the level can't be assessed |
| `paused` | No records now, a level before | The earlier level with its date |

When a source can't be read, its level says "not checked", never zero. Each
number links to the records behind it.

## Next step

The first match is shown; up to two more can be opened.

| When | Step | Where |
| --- | --- | --- |
| More than 20% of at least 5 settled runs failed, expired or hit a limit | Fix, answer or slow down the routine | Routines |
| At least 3 results rejected, and at least half of those decided | Give a smaller task with a stated done sign | Agents |
| At least 3 code results without a decision | Accept or return them | Result evidence |
| Otherwise | Try the nearest unconfirmed level above the current one | Chat, Agents, Skills or Routines |

The first two hold back any suggestion to move up. The person can dismiss a
step or say the current level is enough. After 14 days the same rules say
whether the expected sign is there, is not there, or can't be checked. They
don't claim the step caused it. Rox never turns anything on by itself.

This stays apart from the suggestion feed, which has no scoring by design. It
may link to an open `routine_suggestion` and never writes one.

## Privacy

Only the person sees their level. There is no ranking, no team or owner view,
and no effect on plans or permissions.

## Checks so far

The query and the rules ran against a local database with all migrations: 22
synthetic people and 13 separate checks matched answers written beforehand.
Nine deliberate defects in the query and rules were each caught. The same
author wrote the rules and the answers, so this shows that the rules do what
they say, not that the thresholds are right.

Doubling the delegation threshold changes 11 of the 22 answers, and doubling
the prompt threshold changes 5. Test those two first.

## Before building

1. Compare the levels with how a few people describe their own use, on
   aggregate numbers only.
2. Decide between indexes and a daily rollup. `agent_session` has no full
   index on `owner_id`, and `skill_session_journal` and
   `agent_session_follower` have none that starts with `user_id`. The query
   cost was not measured.
3. Later: store the prompter kind in the session log, and an outcome for
   documents and tasks.

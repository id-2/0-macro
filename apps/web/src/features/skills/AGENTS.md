# Skills Workspace (`apps/web/src/features/skills`)

## What it is

Frontend workspace for `/app/skills`: catalog filtering across starter, personal, team, and extension skills, one-click runtime enable/disable toggles synchronized across tabs via `BroadcastChannel('rox:skills-effective')`, starter skill forking, immutable revisions, and bindings that pin a revision to an agent, routine, or teammate.

## Start here

- `views/shared/skills-workspace.tsx`: The 2-pane split, or one pane at a time when narrow. `views/SkillsView.tsx` is its desktop view; `views/mobile/skills-view.tsx` moves the title, New, and Back into the shell's floating header, where Back closes the open skill first.
- `core/skills-catalog.ts`, `core/skills-broadcast.ts`, `core/skills-controller.ts`: Pure filtering, slugs, preview preparation, cross-tab `BroadcastChannel` bus, and headless workspace state controller.
- `core/builtin-skills/`: Russian titles, descriptions, and instructions of the starter skills, for display only.
- `queries/use-skills.ts`: TanStack Query hooks wrapping `storageServiceClient.skills`. `queries/use-binding-targets.ts` lists the agents and routines a skill can be pinned to.

## Checks

- `bun run --cwd apps/web test -- src/features/skills`
- `bun run --cwd apps/web type-check`
- `apps/web/tests/functional/skills-mobile.spec.ts`: the phone layout under the shell's header.

## Gotchas

- `system` and `extension` skills are read-only; customize them through the Fork flow rather than in-place edits.
- Agents run `markdown_body`, whose SHA-256 the server and bindings store. Never write a translation back into it. A translation shows only while its recorded digest matches the skill's; after changing a starter skill in `crates/ai/code_mode/system_skills`, update the translation and its digest together.
- The open skill does not follow the filter. When the list no longer contains it, the inspector says so instead of closing it.
- Keep unit tests in `core/*.test.ts` with explicit dependency injection and zero `vi.mock()`.

# Skills Workspace (`apps/web/src/features/skills`)

## What it is

Frontend workspace for `/app/skills`: catalog filtering across starter, personal, team, and extension skills, one-click runtime enable/disable toggles synchronized across tabs via `BroadcastChannel('rox:skills-effective')`, starter skill forking, immutable SHA-256 revision inspection, and target bindings for agents, routines, and teammates.

## Start here

- `views/SkillsView.tsx`: Responsive 2-pane desktop split and mobile single-pane catalog/inspector layout.
- `core/skills-catalog.ts`, `core/skills-broadcast.ts`, `core/skills-controller.ts`: Pure filtering, markdown preview parsing, SHA-256 helpers, cross-tab `BroadcastChannel` bus, and headless workspace state controller.
- `queries/use-skills.ts`: TanStack Query hooks wrapping `storageServiceClient.skills`.

## Checks

- `bun run --cwd apps/web test -- src/features/skills`
- `bun run --cwd apps/web type-check`

## Gotchas

- `system` and `extension` skills are read-only; customize them through the Fork flow rather than in-place edits.
- Keep unit tests in `core/*.test.ts` with explicit dependency injection and zero `vi.mock()`.

# Knowledge Base (`apps/web/src/features/kb`)

## What it is

Frontend feature module for Rox Knowledge Base (`/kb`): Universal Inbox capture, database and nested Group tree, sortable record list, live Smart Groups, metadata/preview/links/See Also inspector, and `rox://kb/<id>` deep links.

## Start here

- `views/KbView.tsx`: one, two, or three panes by the view's own width (`@container/kb`), the inspector only for an open record, and the `MobileDrawer` for the tree.
- `context/KbContext.tsx`: Shared scope, selection, capture, and dialog state.
- `queries/use-kb.ts`: TanStack Query hooks wrapping `storageServiceClient.kb` (`@service-storage/kb.ts`).

## Boundaries

- Domain/helpers: `core/kb-uri.ts`, `core/source-capture.ts` (what the capture form will do), and `core/file-capture.ts` (reused by `features/command/kb-items.ts`).
- What the app does with a record's document (open it, put it on a board) comes in as `documentActions` from `route-views.tsx`, so the view needs no split layout. Cards reach a board through `block-canvas/primitives/pending-cards.ts`.
- Routing & chrome: `routes/routes.ts`, `routes/lazy-route-views.ts`, `components/app/sidebar-next/nav-items.ts`, and `components/app/split-layout/componentRegistry.tsx`.

## Checks

- `bun run --cwd apps/web test -- src/features/kb src/features/command/kb-items.test.ts`
- `bunx --cwd apps/web playwright test --config tests/kb/playwright.config.ts`

## Gotchas

- Canonical URI scheme is `rox://kb/<id>` only; `x-devonthink*` and `x-rox://` must remain rejected.
- All UI strings must live in `src/lib/i18n/locales/en/kb.ts` and `src/lib/i18n/locales/ru.ts` using `formatLocale()` for dates/numbers and no em dashes.

## Related

- Rules: `.agents/rules/` · Backend: `crates/documents/kb/AGENTS.md` · Docs: `docs/design/kb-phase1.md`, `docs/agent-guide/kb.md`

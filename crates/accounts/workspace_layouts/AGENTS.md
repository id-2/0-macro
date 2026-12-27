# workspace_layouts

Named workspace layouts ("Research", "Development"): a person's open tabs and
how their panes tile, saved so another device restores them. Served at
`/user/workspace-layouts` by authentication_service; the web side is
`apps/web/src/features/workspace-layouts`. Layers: [`core`](core/AGENTS.md), [`inbound`](inbound/AGENTS.md), [`outbound`](outbound/AGENTS.md).

## Gotchas

- A tab's `url` is relative to the app's mount and read only by the web
  router. It grants nothing: opening it runs the entity's own access check.
- The client picks the layout's id, so a retried create returns the saved
  layout instead of a name conflict.
- These are not saved views (`crates/databases/saved_views`), which store one
  list's filters.

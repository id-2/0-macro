# Workspace layouts

Named copies of the open tabs, split panes and pane sizes, saved per user on
the server and opened on any of their devices.

## Start here

- `core/workspace-layout.ts`: the saved shape and how a capture becomes one.
- `context/workspace-layout-host.ts`: what the window must do: capture its
  layout and open another. `workspace-layout-host.ts` at the root builds it
  over the desktop tab manager, or the split router where there are no tabs.
- `open-workspace-layouts.ts`: the entry point; loads the dialog on demand.

## Gotchas

- A window without tabs (browser, Windows) shows a layout's active tab only.
  Saving over a layout there replaces that tab and keeps the others.
- Opening a layout closes every tab, background ones too, through leave guards, so a
  refused close leaves the window as it was.
- A saved URL holds only what the panes own: `portableLayout` drops
  `referral_code` and other global query keys.
- Layouts are a personal view of links: opening one grants no access.

## Checks

From `apps/web`:

- `bun run test src/features/workspace-layouts src/components/app/tab-layout src/lib/split-router`

Backend: `crates/accounts/workspace_layouts`.

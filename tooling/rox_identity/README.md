# Rox identity

The installed icon is Titanium. The Appearance panel can switch the in-app
mark, tab, web notification icon, colored status icon and running Dock tile to
Clear, Frost or Prism. Installed launchers and system monochrome templates
remain stable. Explicit palette choices for the four-cell mark take precedence
over the material. Select “Match the material” to follow the main icon.

## Motion

- A reflection follows the pointer only within a glass tile. The native clock
  supplies its own bounded highlights without global pointer access.
- The loader accepts Rox One v4 JSON, up to 150,000 bytes and 40 steps. It
  validates symbol indices 0–8, effect indices 0–55, hold times 0–30 seconds
  and transition times 0.1–10 seconds. Optional material and reflection
  settings apply on import. The runtime uses its own stroke and palette.
  Markup, URLs and per-step colors are excluded from the player.
- Import affects the loading loop only. The intro, status, errors, approvals
  and transfers keep their own paths and durations. Reduced motion uses
  still frames. The status menu pause applies to native motion.
- On supported desktop builds the status menu opens the current waiting
  or failed session. The same commands are exposed in the Dock menu when
  the runtime's application delegate has no existing Dock menu. They do
  not change task state. The colored Dock mark can show up to three
  measured progress values. Older builds negotiate fewer fields.

## Generate assets

From the repository root, use `bun tooling/rox_identity/products.ts OUTPUT`
with an empty output directory. It creates one base SVG per material and a
still and animated SVG for every section, indexed by `manifest.json`. The
Appearance panel uses the same renderer to export a single section. The
product set is for export and does not overwrite navigation preferences.
A new section must have a motion track, product glyph and localized name.

Run `bun tooling/rox_identity/desktop.ts --check` and
`bun tooling/rox_identity/export.ts --check` to verify the native tracks
and site artwork. The static web notification PNGs are 256px idle frames
from the desktop renderer. Re-export them if a material changes.

See [iOS extensions](../../apps/web/docs/ios-releases.md) for the simulator,
entitlements and signing. The widget starts with sharing disabled. Users
can opt into status or status with measurements separately for each account.
The viewer never authorizes actions from a widget.

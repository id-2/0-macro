# Rox identity

The installed icon uses Liquid Glass Clear. The Appearance panel can switch the in-app
mark, tab, web notification icon, colored status icon and running Dock tile to
Clear, Frost or Prism. Installed launchers and system monochrome templates
remain stable. Explicit palette choices for the four-cell mark take precedence
over the material. Select “Match the material” to follow the main icon.

## Shared mark

The default logo loops R → O → X → R without hover. Each letter holds for
620 ms and changes shape for 580 ms. Boot, sign-in, onboarding, the workspace,
the live mark’s first cell, browser tab, running desktop icons and website
artwork share the same 3.6 s sequence. The Clear glyph uses a solid #4F91BC
stroke with round ends, 9.2 units wide in a 100-unit tile. Only the background
catches light. The tile itself draws its continuous 26-unit radius. Avoid
wrapping it in a second rounded clip, outline or inset shadow.

Browser components share a clock and sleep during holds and while hidden.
The favicon advances separately, throttled in the background. Unread and
transfer signals sit beside the letters. System reduced motion, explicit
pause, editor scrubbing and snapshot-only surfaces can show a single pose.
Browsers can throttle tab updates or cache the first frame. Installed app
icons, pinned shortcuts, push icons and widget snapshots use the same geometry.

## Edit a sequence

Open **Appearance → Rox icon**. Choose Clear, Frost or Prism. Under Loading
animation choose a loop and expand Edit steps. Select a tile to change its
symbol, outgoing effect, hold or move time in milliseconds. The horizontal
controls move the selected step in the sequence. Add inserts Play after it.
Select a step to stop at its starting pose. Drag the slider to inspect
the transition into the next step, including the last-to-first join.
Play runs just that transition. Loop or closing the editor returns to
the shared clock. With reduced motion, use the slider to inspect poses.
Save JSON before replacing a custom sequence. Import JSON restores it locally.
Reset motion restores Play. With the main icon selected, enable Animation to
export the current sequence as SVG.

| Loop | Duration | Movement |
| --- | ---: | --- |
| [Play](rox-play.motion.svg) | 4.90 s | R, O, squircle, square, X, ↖, ↑, →, Play, triangle |
| Compass | 3.45 s | All eight directions |
| Bubble | 2.975 s | Round, square and eye variations |
| Sprint | 2.64 s | A short Play and letter sequence |
| Ripple | 3.42 s | Lens, wave and crease effects |
| Classic | 5.08 s | Original letter sequence |

## Motion

- A reflection follows the pointer only within a glass tile. The native clock
  supplies its own bounded highlights without global pointer access.
- The loader accepts Rox One v4 JSON, up to 150,000 bytes and 40 steps. It
  validates symbol indices 0–18, effect indices 0–71, hold times 0–30 seconds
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
  measured progress values in independent lanes below the glyph. Older builds negotiate fewer fields.
- On macOS open **Rox Control Center** from the menu bar. Pin one group
  to the bar and select it again to hide it. Counters clear at sign-out.
  Active work and transfers run at 1.125×, 1.25× or 1.375× for 1–2, 3–7 or
  at least eight concurrent operations of the same type. Downloads without
  byte totals show direction and count. See the [native guide](../../apps/web/tauri/src-tauri/README.md)
  and [spatial components](spatial.md).

## Local verification

From an installed checkout run `node tooling/rox_identity/check.mjs`.
It runs generation checks, scoped unit tests, the desktop and touch
Playwright scenarios, the website build and the web typechecks sequentially. It reports
all failed or missing checks and returns a nonzero status on any failure.
The browser suite requires the web build toolchain, Chromium and Just.
The Apple checks remain separate. On a Mac run
`bun tooling/rox_identity/check-apple.mjs --simulator`. For a signed
widget build, use `--signed PATH.app` to check the embedded extensions.

## Generate assets

Run `bun tooling/rox_identity/export.ts` first. It writes the no-script
animated SVGs, the website tab controller, the loading preview and the
launcher master. When mark bytes change, refresh the version on public SVG
references in the entry HTML, marketing components, prerenderer and tests
using the first 12 hex characters of the file SHA-256. Propagate matching
assets to the standalone rox.one and screens.rox.one repositories.

Use `node apps/web/tauri/src-tauri/icons/regenerate.cjs --check` to verify the
installed art without replacing assets. It compares decoded pixels for
PNG files so compression alone cannot invalidate an icon. Omit the flag
to regenerate the set from the Clear master.

From the repository root, use `bun tooling/rox_identity/products.ts OUTPUT`
with an empty output directory. It creates six main loops, one base SVG per material and a
still and animated SVG for every section, indexed by `manifest.json`. The
Appearance panel uses the same renderer to export a single section. The
product set is for export and does not overwrite navigation preferences.
A new section must have a motion track, product glyph and localized name.

Run `bun tooling/rox_identity/desktop.ts --check` and
`bun tooling/rox_identity/export.ts --check` to verify the native tracks
and site artwork. The static web notification PNGs are 256px idle frames
from the desktop renderer. Re-export them if a material changes.
Run `bun tooling/rox_identity/spatial.ts --check` to compare the Swift data.
Omit `--check` to update generated tracks and shared data. The desktop
renderer separates the contour from the tile and the status overlay.
It applies the selected colors at runtime. See the [remaining checks](../../TODO.md).

See [iOS extensions](../../apps/web/docs/ios-releases.md) for the simulator,
entitlements and signing. The widget starts with sharing disabled. Users
can opt into status or status with measurements separately for each account.
The viewer never authorizes actions from a widget.

# ToDo

## Liquid Glass and activity surfaces

Keep sign-off evidence against the exact revision under review. Local checks
can proceed independently of hosted CI. See the [identity guide](tooling/rox_identity/README.md).

### Before release

- [ ] Run the web typecheck with enough memory. Run the identity, theme,
  transfers, desktop activity, session and locale tests and scoped lint.
  Open Appearance on a small touch screen and desktop. Exercise all six
  presets, 1 and 40 steps, reorder, reload, malformed import, reduced motion
  and hidden tabs. Reopen an exported JSON file and compare the SVG timeline.
- [ ] Rebuild the launcher set using the canonical Sharp generator. Review
  antialiasing, highlights and transparency against the current raster exports.
  Commit the canonical output after visual review. Run the desktop, site and
  spatial generation checks and verify a second generation has no diff.
- [ ] Build the full macOS CEF and Wry clients and run the native activity
  tests. Verify menu-bar pin, unpin, 99+ overflow, pause, Dock priorities,
  three simultaneous measured tasks, failed and waiting session links,
  loss of the active window and logout with a second account. Ensure a click
  opens the right session without authorizing a decision.
- [ ] Test the signed app on macOS with light and dark menu bars, increased
  contrast and reduced motion. Check cold launch, the installed icon,
  notification icons and recovery after sleep with no lingering timer.
- [ ] Run the Swift package tests and `just ios-widgets` on the simulator.
  Build the standard app without the extension and the opt-in version with
  the widget profile and shared app group. On a physical iOS 17+ device,
  check status-only and measurements modes, lock screen, Dynamic Island,
  stale state, revocation, logout and navigation after an account switch.
- [ ] On Android verify adaptive and monochrome icons, launch screen, file
  upload and download, the WebView settings editor and notifications. Check
  installed web shortcuts and unread favicon badges in supported browsers.

### Platform and tooling follow-up

- [ ] Integrate the [spatial view](tooling/rox_identity/spatial.md) into a
  visionOS host when a target exists. Verify depth, system hover, contrast
  and reduced motion on the simulator and device. The existing SwiftUI preview
  covers the component only.
- [ ] Re-run `just check` in a complete checkout. Track the pre-existing
  dependency scan, agent-guide guardrails and crate-layout failures separately
  and compare the result on the base and feature revisions.
- [ ] Keep hosted CI deferred until runner access is available. Re-run the
  required checks on this revision before relying on hosted status. Keep
  branch protection and release workflows unchanged.

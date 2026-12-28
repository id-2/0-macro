# ToDo

## Liquid Glass and activity surfaces

Keep sign-off evidence against the exact revision under review. Local checks
can proceed independently of hosted CI. See the [identity guide](tooling/rox_identity/README.md).

### Local acceptance

- [ ] Run `node tooling/rox_identity/check.mjs` from an installed checkout.
  It includes the desktop and touch editor suite, bounds, imports, exports,
  generation checks and web typechecks. Record the revision and results.

- [ ] On a clean and an upgraded browser profile, watch two complete R → O → X → R
  cycles at first paint, registration, sign-in, passkey retry, onboarding and
  in the workspace. Check the tab before sign-in, after sign-out, with an
  unread dot during a download, after restoring a hidden tab and with reduced
  motion enabled. Repeat on the packaged desktop client.
- [ ] Verify refreshed site artwork and tab animation on deployed marketing,
  download, article, docs and screens pages after the independent releases.
  Check Safari tab caching and pages with restricted scripts.

### Before release

- [ ] Run scoped lint. In the app verify focus by keyboard, rapid edits
  to a selected step, pausing in a hidden tab, restoring a draft and native
  file handoff on mobile. Compare the saved motion with the active preview.
- [x] Compare the 101 launcher assets and generated website, Dock and spatial
  data against their sources locally.
- [ ] Regenerate in a clean worktree and confirm a second run produces no diff.
  Review the 16 and 32 px edges and the large installed icon on a device.
- [ ] Build the full macOS CEF and Wry clients and run the native activity
  tests. Verify menu-bar pin, unpin, 99+ overflow, pause, Dock priorities,
  three simultaneous measured tasks, failed and waiting session links,
  loss of the active window and logout with a second account. Ensure a click
  opens the right session without authorizing a decision.
- [ ] Test the signed app on macOS with light and dark menu bars, increased
  contrast and reduced motion. Check cold launch, the installed icon,
  notification icons and recovery after sleep with no lingering timer.
- [ ] Compare the ordinary Xcode target bundle identifiers with the last
  signed archive. They differ from the widget overlay. Preserve upgrade
  continuity and app group access before changing any release identifiers.
- [ ] Run `bun tooling/rox_identity/check-apple.mjs --simulator` on macOS.
  Use `--signed PATH.app` for entitlement and embedded bundle verification.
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

# Vendored: Open Design edit mode

- Upstream: https://github.com/nexu-io/open-design
- Release: `open-design-v0.27.4`
- Commit: `ed27ee546ea8a3a99e8842dbf118c4ecce8073e1`
- Path: `apps/web/src/edit-mode/` (`bridge.ts`, `source-patches.ts`, `types.ts`)
- Licence: Apache-2.0 (`LICENSE` in this directory). Upstream ships no `NOTICE` file.

The three files are copied unchanged. The editor is not published as an npm
package; it lives inside the upstream Next.js app, so the framework-free edit
core is vendored instead: the in-frame bridge script (`buildManualEditBridge`)
and the source patcher (`applyManualEditPatch`).

`../../deck-source.ts` adapts `annotateManualEditSourcePaths`,
`sourcePathForElement` and `serializeHtmlDocument` from upstream
`apps/web/src/runtime/srcdoc.ts` at the same commit (Apache-2.0).

To update: copy the same files from a newer tag, update tag and commit above,
and rerun the `rox.open-design` tests.

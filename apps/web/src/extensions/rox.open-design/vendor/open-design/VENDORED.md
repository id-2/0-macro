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

## Deck templates

`design-templates/html-ppt-zhangzara-*/` (32 templates: `LICENSE`,
`template.json`, `example.html`) are copied unchanged from upstream
`design-templates/` at the same commit. Each is MIT, by Zara Zhang; the list
and licence text are in `extensions/rox.open-design/ATTRIBUTION`. `SKILL.md`
files are left out. `../../templates.ts` reads `template.json` with the
package and loads each `example.html` only when it is previewed or used.

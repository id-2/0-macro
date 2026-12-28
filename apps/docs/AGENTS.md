# docs

Customer-facing reference for `rox.one/docs`, built and styled by
`apps/marketing` (`src/features/documentation`). Keep one content source here; never
duplicate guides in the website.

## Recipes

- Navigation is `docs.json`; pages are MDX with YAML frontmatter. `README.md` covers
  publication and the ordered host cutover.
- Rename, move or remove a page or heading: update app links to
  `https://docs.rox.one/<page>#<heading>` in the same change.
- Consolidate a page: keep its details, add permanent redirects to `docs.json` and
  `apps/marketing/seo/page-redirects.json`, and run the redirect check.

## Checks

From `apps/marketing`: `bun run dev` (preview at `/docs`); `bun run build` (validates MDX,
links, assets and prerendered pages); `bun run check:docs-redirects`.

## Gotchas

- Every guide has one page, `/docs/<slug>`; the feature page links to it and never repeats
  it. A guide with a feature page leaves out its videos and drawn demos.
- The menu is nine sections in `docs.json`, each with an `icon`. A page's `sidebarTitle` is
  its Russian name in the menu and its heading; `keywords` adds the words people search for.
- Keep the «Как всё связано» section in order: Company graph, AI tagging, Automatic
  permissions, Workspace events, Unified search. Keep guide URLs when renaming them.
- Retired pages stay unpublished with redirects: the MCP tool reference → MCP setup, the
  billing guide → `/pricing`, the web keyboard shortcut guide → Support.
- Document only the hosted product (self-hosting only briefly in Security); no internal
  tooling, infrastructure, unreleased features or placeholder pages.
- CRM merge guidance keeps company history on the kept company and person history on
  the kept person once record Activity reaches customers (until then the page leaves
  merge history out); viewing a record does not grant access to private properties.
- Keep Security brief: no certification Rox does not hold itself, and its contacts.
- What is not open yet (`apps/marketing/seo/availability.json`) gets `<Soon of="mcp">`.

## Style

- Terminology: **Block** per the `customer-docs` skill; **gate** for a form's conditional
  answer check; **@mention**, **channel**, **agent**, **workspace**, **personal memory**
  and **team memory**; **Signal** and **Noise** capitalized; third-party names as their
  owners write them.
- Active voice, second person, one idea per sentence, sentence-case headings; bold UI
  elements, code-format files, commands and paths, `<kbd>` for keys.
- Tutorial videos embed from `https://rox.one/video/tutorials/<id>.mp4` with
  `<id>-poster.jpg`, published from `apps/marketing/public/video/tutorials/`.
- Illustrate with `<GuideGraphic kind="…" label="…" />` from the registered feature-page
  scenes, never product screenshots; existing external captures and diagrams may stay.

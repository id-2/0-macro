# Knowledge Base

Knowledge Base (`/kb`) provides a clean-room three-pane workspace for capturing files, notes, web clips, and emails (`.eml`), organizing records into databases and nested Groups, tagging, running live Smart Groups, and inspecting bidirectional `@links` and ranked `See Also` recommendations.

## Routes and Deep Links

- Primary route: `/kb` (optional query params: `record`, `database`, `group`, `smartGroup`).
- Canonical item link scheme: `rox://kb/<document_id>`. Legacy or alien schemes (`x-devonthink*`, `x-rox://`) are rejected by `parseKbItemLink` and in `Cmd+K` / `/kb` search.
- Sidebar / rail entry: `Knowledge Base` (`nav.kb`) using `@phosphor/books.svg` and `@phosphor-fill/books-fill.svg`, also registered in the split-layout component registry.

## Layout and Navigation

- Panes follow the width of the KB view itself, not the window, so a narrow split gets fewer of them. The preview takes room only once a record is open; its × (`kb-mobile-back-to-list`) closes it.
- **Wide view (from `62rem`):** left navigation tree (`Inbox`, `Databases` + nested `Groups`, `Smart Groups` with live batched counts, `Tags`), sortable record list (`KbRecordList`), and, for an open record, the inspector (`KbInspectorPane`). From `44rem` the list and the inspector stand side by side and the tree moves to the drawer.
- **Narrow view and phone:** Single-pane list view (`KbRecordList`) with a top bar drawer button (`kb-mobile-nav-trigger`) that opens `MobileDrawer` (`kb-mobile-drawer`) containing `KbNavigationTree`. Selecting a record replaces the list with the full-width inspector (`kb-mobile-back-to-list` returns to the list).

## Capture, Triage, Search, and Inspector

- **Capture:** Multi-file upload (`kb-file-input`) accepts `.pdf`, `.md`, `.markdown`, `.html`, `.htm`, `.eml`, `.txt`, `.png`, `.jpg`, `.jpeg`, `.webp`, and **Quick Note / URL** (`kb-quick-note-btn`) captures Markdown, HTML, `.eml`, or plain text into the Universal Inbox (or the active Group). An empty Inbox, database, or Group offers both as buttons and lists the formats, the 10 MB limit, and that text on images is not recognized. A search without matches offers **Clear search** instead. In the capture form a hint (`kb-dialog-capture-hint`) says what **Capture** will do: a URL alone is fetched, pasted text is saved as it is with the URL as its source; the button stays disabled until there is a title, a URL, or content.
- **Quote cards:** Selecting text in a Markdown document and choosing **Save as quote card** (quotes icon; **Quote card** on touch) captures the text into the Universal Inbox as a Markdown document of its own. Needs edit access to the source document, because it registers the block the selection starts in. The inspector's `Info` tab shows **Quoted from** with **Open source** (`kb-open-source-block`), which opens that block wherever it lives now; it is hidden when the viewer cannot open the source document or the block is gone. A card is one document: place it on several canvases as a reference and an edit shows on each.
- **Open and add to board:** For a record that is a live document (a quote card), the inspector offers **Open document** (`kb-open-document`) and **Add to board** (`kb-add-to-board`). The second asks for a canvas (`kb-board-dialog`), opens it, and puts the document's preview card in the middle of the view, beside any card already there. The canvas stores only the placement. A view-only canvas takes no card and says so. Files the Knowledge Base stores itself (uploads, notes, mail) have neither button: they are not documents the rest of the app can open.
- **Filing and Tagging:** In the inspector (`Info` and `Tags` tabs), file records into a Group (`kb-file-to-group-<projectId>`), move back to Inbox (`kb-move-to-inbox-btn`), add/remove tags (`kb-tag-input`, `kb-add-tag-btn`), or copy the canonical `rox://kb/<id>` item link (`kb-copy-item-link-btn`).
- **Type filter:** `kb-type-filter` narrows the open place, a Smart Group included, to documents, quotes, PDF, images, HTML files, or emails (`kb-type-<type>`). Pages saved from a link are stored as Markdown and count as documents. It stays on while moving between places; with nothing of that type, **Show all types** clears it.
- **Search and Smart Groups:** `kb-search-input` queries `/kb/v1/search` with FTS and tag filters (`sort` by `updated_at`, `created_at`, `name`, or `rank`). Smart Groups (`kb-new-smart-group-btn`) persist predicates (`query`, `tags`, `fileTypes`, `inboxState`) in `saved_view` and surface live match counts in the tree.
- **Preview, Links, and See Also:** `.eml` records render a structured header card (`Subject`, `From`, `To`, `Date`, `Message-ID`) above the extracted body. `Links` displays accessible outbound references (`rox://kb/<id>` / document mentions) and inbound backlinks. `See Also` displays ranked related records with `rank`.

## Global Search (`Cmd+K`)

- `useKbCommandItems` searches `/kb/v1/search` (limit `25`, `sort: 'rank'`, `sortDirection: 'desc'`) and supports direct `rox://kb/<id>` resolution.
- Result rows expose **Reveal in Group** (`cmdk-kb-reveal-<id>`) and **Copy Item Link** (`cmdk-kb-copy-<id>`).

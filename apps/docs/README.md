# Rox documentation content

These are the canonical guides used by the public website at `rox.one/docs`.
The website in `apps/marketing` compiles the MDX, owns the navigation and styling,
and publishes the guides, screenshots, videos, and Markdown in the same build as
the product pages. Do not maintain a separate copy of the content in marketing.

## Edit and preview

Edit the MDX here and the navigation in `docs.json`, then run `bun run dev` in
`apps/marketing` and open `/docs`. The website watches this directory for changes.
The existing Mintlify component syntax is supported by the website's
`DocumentationContent` components; no Mintlify runtime is needed.

Wrap a notice about something that is not open yet in `<Soon of="mcp">` and text that is
only true once it is in `<Open of="mcp">`; both follow the switch in
`apps/marketing/seo/availability.json`.

The outdated MCP tool reference is retired. Its former URLs redirect to MCP
setup; clients discover current tools through the connected MCP server.

## Publication and domain cutover

The website build renders every guide at `/docs/<slug>`; the matching product page
links there. The compiler omits the old demos and screenshots of a guide that has a
product page, because that page already presents the current UI. Assets use
`/docs-assets`; Markdown exports keep their source paths, and the LLM indexes link
to canonical pages.

`docs.json` is also the website's menu: nine sections, each with an icon. A guide's
`sidebarTitle` is its Russian name in the menu and its page heading, `title` stays the
English name, and `keywords` lists words people search for that the text does not use.
The order there sets the previous and next links.

`apps/marketing/seo/page-redirects.json` drives permanent 308 redirects on the
website's local servers and CloudFront function. The build also emits static
fallbacks for other hosts. Deploy the website stack together with the site to
activate the edge records. `/migrate` leads to the switching guide. The retired FAQ
leads to Pricing, with its remaining guidance in Email, the switching guide, Teams &
Admin, and Security. Queries and fragments survive redirects, and the retired
`#guide` anchors of product pages open the guide.

`docs.json` contains the permanent redirect records for the old Mintlify host,
pointing directly at the final destination. Keep both maps in sync, with the catch-all last so specific page rules take precedence. 

The migration includes the 214 URLs published in the old host's sitemap on
2026-11-06 (`apps/marketing/seo/legacy-docs-paths.json`). Pages absent from this
checkout were restored from `origin/main` at `23658392c9`; existing guide edits
were preserved. Keep this URL inventory as a regression baseline, even when a
page is renamed or removed. Add a specific redirect before the catch-all when a
guide moves. Do not send missing guides to the homepage to disguise a 404.

Run `bun run check:docs-redirects` in `apps/marketing` after building. It validates
all recorded URLs, current guides, Markdown exports, trailing slashes, and media
against actual build files. Add `--origin=http://localhost:<preview-port>` to
check that every destination returns HTTP 200 from a static preview. The full
website build runs this check automatically.

Deploy and verify the website **before** publishing the Mintlify redirect config.
The old host must continue serving redirects after the migration: do not delete
its Mintlify project or DNS record. To retire Mintlify hosting later, first move
these same redirect rules to a replacement host with a valid `docs.rox.one`
certificate. Publishing redirect records and changing DNS require the separately
authorized cutover; neither is performed by local checks. After publishing,
check the old hostname itself for 308 responses and follow every sitemap URL to
a 200 destination before considering the migration live.

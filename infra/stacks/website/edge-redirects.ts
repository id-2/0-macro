/**
 * Installer links that are not published yet lead to the download page, which
 * says so (`apps/marketing/seo/availability.json`). Rox builds no Windows
 * installer, but the previous site had a link to one.
 */
export function openInstallerRedirects(
  redirects: Record<string, string>,
  open: readonly string[]
) {
  return Object.fromEntries(
    Object.entries({
      '/download/windows': '/download',
      ...redirects,
    }).map(([source, destination]) => [
      source,
      open.includes(source) ? destination : '/download',
    ])
  );
}

/** Retired tool URLs share an edge rule instead of hundreds of map entries. */
export function compactEdgeRedirects(redirects: Record<string, string>) {
  return Object.fromEntries(
    Object.entries(redirects).filter(([source, destination]) => {
      const isTool = /^\/(?:docs\/)?AI\/mcp\/tools\/[^/]+$/.test(source);
      const target = source.endsWith('.md')
        ? '/docs/AI/mcp/overview.md'
        : '/docs/AI/mcp/overview';
      return !isTool || destination !== target;
    })
  );
}

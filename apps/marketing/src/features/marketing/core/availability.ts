import availability from '../../../../seo/availability.json';

/**
 * What people can already get, from `seo/availability.json`, the one switch for
 * it. The site never sends anyone to something that does not work yet: a closed
 * item is marked as coming soon, and its buttons open the web app.
 */
export const OPEN: {
  /** Installer paths of `download-redirects.json` whose file is published. */
  installers: readonly string[];
  /** Store apps published as Rox: `ios`, `android`. */
  phoneApps: readonly string[];
  /** The public MCP server answers at its address. */
  mcp: boolean;
  /** RoxD has a release to install. */
  roxd: boolean;
  /** security.rox.one is up. */
  trustCenter: boolean;
} = availability;

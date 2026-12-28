import availability from '@availability';

/**
 * What people can already get, from `apps/marketing/seo/availability.json`,
 * the one switch the website and the app share. The app never sends anyone to
 * an address that does not work yet: a closed item reads as coming soon.
 */
export const OPEN: {
  /** Installer paths of `download-redirects.json` whose file is published. */
  installers: readonly string[];
  /** Store apps published as Rox: `ios`, `android`. */
  phoneApps: readonly string[];
  /** The public MCP server answers at its address. */
  mcp: boolean;
  /** roxd has a release to install. */
  roxd: boolean;
} = availability;

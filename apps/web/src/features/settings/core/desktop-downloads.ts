import { OPEN } from '@core/constant/availability';
import { ResultAsync } from 'neverthrow';
import { match } from 'ts-pattern';

/** A computer Macro ships a desktop app for. */
export type DesktopSystem = 'macos' | 'linux';

/** A desktop installer: one per system, and one per Mac architecture. */
export type DesktopPlatform = 'macos' | 'macos-intel' | 'linux';

/**
 * The website's stable installer links, the same ones its `/download` page
 * uses: the edge redirects each to the current release's installer
 * (`apps/marketing/seo/download-redirects.json`).
 */
export const DESKTOP_DOWNLOAD_URLS: Record<DesktopPlatform, string> = {
  macos: 'https://rox.one/download/mac',
  'macos-intel': 'https://rox.one/download/mac-intel',
  linux: 'https://rox.one/download/linux',
};

const DESKTOP_PLATFORMS: DesktopPlatform[] = ['macos', 'macos-intel', 'linux'];

/** The installers a release has published; a link to any other leads nowhere. */
export function publishedInstallers(
  open: readonly string[] = OPEN.installers
): DesktopPlatform[] {
  return DESKTOP_PLATFORMS.filter((platform) =>
    open.includes(new URL(DESKTOP_DOWNLOAD_URLS[platform]).pathname)
  );
}

export function installerSystem(platform: DesktopPlatform): DesktopSystem {
  return platform === 'linux' ? 'linux' : 'macos';
}

/**
 * The desktop system this browser runs on, or undefined for one Macro has
 * no installer for (Windows, ChromeOS, phones).
 */
export function detectDesktopPlatform(
  userAgent: string
): DesktopSystem | undefined {
  if (/android|cros/i.test(userAgent)) return undefined;
  if (/linux/i.test(userAgent)) return 'linux';
  if (/macintosh|mac os x/i.test(userAgent) && !/iphone|ipad/i.test(userAgent))
    return 'macos';
  return undefined;
}

export type MacArchitecture = 'arm' | 'x86';

/** `navigator.userAgentData`, which only Chromium browsers have. */
export interface UserAgentData {
  getHighEntropyValues(hints: string[]): Promise<{ architecture?: string }>;
}

/**
 * The Mac's processor, when the browser says. Every Mac browser's user agent
 * names Intel, so only Chromium's architecture hint tells the two apart;
 * Safari and Firefox leave it unknown.
 */
export async function readMacArchitecture(
  data: UserAgentData | undefined
): Promise<MacArchitecture | undefined> {
  if (!data) return undefined;
  // A browser could also throw before returning a promise.
  const values = await ResultAsync.fromThrowable(
    () => data.getHighEntropyValues(['architecture']),
    () => undefined
  )();
  if (values.isErr()) return undefined;
  const { architecture } = values.value;
  return architecture === 'arm' || architecture === 'x86'
    ? architecture
    : undefined;
}

/**
 * The published installers to offer, the one for this computer first. A Mac's
 * two sit together, its own architecture first and Apple silicon when unknown.
 */
export function desktopInstallers(options: {
  system: DesktopSystem | undefined;
  architecture: MacArchitecture | undefined;
  published: readonly DesktopPlatform[];
}): DesktopPlatform[] {
  const mac = macInstallers(options.architecture);
  const all: DesktopPlatform[] =
    options.system === 'linux' ? ['linux', ...mac] : [...mac, 'linux'];
  return all.filter((platform) => options.published.includes(platform));
}

function macInstallers(
  architecture: MacArchitecture | undefined
): DesktopPlatform[] {
  return match(architecture)
    .with('x86', (): DesktopPlatform[] => ['macos-intel', 'macos'])
    .with('arm', undefined, (): DesktopPlatform[] => ['macos', 'macos-intel'])
    .exhaustive();
}

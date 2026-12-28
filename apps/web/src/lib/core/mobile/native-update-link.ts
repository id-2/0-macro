import { invoke } from '@app/lib/tauri/invoke';
import { OPEN } from '@core/constant/availability';

export type StorePlatform = 'ios' | 'android';

/**
 * Rox's own store listings. The App Store gives an app its address when it is
 * first published, so add the iOS one here when `phoneApps` opens `ios`.
 */
const STORE_LISTINGS: Partial<Record<StorePlatform, string>> = {
  android: 'https://play.google.com/store/apps/details?id=com.rox.one.mobile',
};

/**
 * Store listing for the app, or undefined until Rox is published there. HTTPS
 * works even when the Play Store app is absent.
 */
export function storeListingUrl(platform: StorePlatform): string | undefined {
  return OPEN.phoneApps.includes(platform)
    ? STORE_LISTINGS[platform]
    : undefined;
}

/** Keep the current app usable when the operating system cannot open the link. */
export async function openNativeUpdateLink(
  platform: StorePlatform
): Promise<boolean> {
  const url = storeListingUrl(platform);
  if (!url) return false;
  try {
    await invoke('plugin:opener|open_url', { url });
    return true;
  } catch (error) {
    console.error('[native-update] unable to open store', error);
    return false;
  }
}

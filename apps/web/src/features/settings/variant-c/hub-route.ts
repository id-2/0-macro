import type { SettingsTab } from '@core/constant/SettingsState';
import {
  settingsSlugToTab,
  settingsTabToSlug,
} from '@core/constant/settingsTabsConfig';
import { z } from 'zod';
import {
  hubSubTabToLegacyTab,
  resolveHubTarget,
  type SettingsHubId,
} from './hub-config';

type HubTarget = { hub: SettingsHubId; subTab: string };

/**
 * The hub section shown, in the settings pane's own search. The path names the
 * settings tab; this tells apart sections that share one (Notifications).
 */
export const settingsHubSearch = {
  namespace: 'settings',
  schema: z.object({ tab: z.string().optional() }),
  defaults: { tab: undefined },
};

/** Pane path of a hub section. An unprefixed `?tab=` would be dropped by the split router. */
export function settingsHubPath(
  hub: SettingsHubId,
  tab: SettingsTab,
  subTab: string
): string {
  const own = resolveHubTarget(tab);
  // A search result can live in another section than its own tab opens.
  const pathTab =
    own.hub === hub && own.subTab === subTab
      ? tab
      : hubSubTabToLegacyTab(hub, subTab);
  const query = new URLSearchParams({
    [`s0.${settingsHubSearch.namespace}.tab`]: subTab,
  });
  return `/settings/${settingsTabToSlug(pathTab)}?${query}`;
}

/**
 * The hub section a settings URL shows. `subTab` counts only while it belongs
 * to the path's tab: pane search carries over between settings paths, so it can
 * be left over from the section shown before.
 */
export function routedHubTarget(
  tab: SettingsTab,
  subTab: string | undefined
): HubTarget {
  const target = resolveHubTarget(tab, subTab);
  return hubSubTabToLegacyTab(target.hub, target.subTab) === tab
    ? target
    : resolveHubTarget(tab);
}

/** Path for a link from before sections lived in pane search: `/settings/<hub>?tab=<section>`. */
export function legacyHubLinkPath(
  slug: string | undefined,
  subTab: string
): string | undefined {
  const tab = settingsSlugToTab(slug);
  if (!tab) return;
  const target = resolveHubTarget(tab, subTab);
  if (target.hub === 'admin' || target.subTab !== subTab) return;
  return settingsHubPath(
    target.hub,
    hubSubTabToLegacyTab(target.hub, subTab),
    subTab
  );
}

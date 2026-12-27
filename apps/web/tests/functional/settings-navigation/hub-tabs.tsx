import '../../../src/index.css';
import {
  getVisibleSubTabs,
  hubSubTabToLegacyTab,
} from '@app/features/settings/variant-c/hub-config';
import {
  routedHubTarget,
  settingsHubPath,
} from '@app/features/settings/variant-c/hub-route';
import { SettingsHubTabs } from '@app/features/settings/variant-c/SettingsHubTabs';
import { macroLightTheme } from '@app/features/theme/themes/rox-light';
import { applyTheme } from '@app/features/theme/utils/themeUtils';
import { settingsSlugToTab } from '@core/constant/settingsTabsConfig';
import { createSignal } from 'solid-js';
import { render } from 'solid-js/web';

/** The strip over the path each selection opens, as the Settings panel reads it. */
function HubTabsFixture() {
  const [path, setPath] = createSignal('/settings/connections');
  const shown = () => {
    const url = new URL(path(), window.location.origin);
    const tab = settingsSlugToTab(url.pathname.split('/').at(-1)) ?? 'Account';
    return routedHubTarget(
      tab,
      url.searchParams.get('s0.settings.tab') ?? undefined
    );
  };
  return (
    <main class="h-dvh bg-panel text-ink">
      <SettingsHubTabs
        tabs={getVisibleSubTabs('integrations')}
        active={shown().subTab}
        onSelect={(subTab) =>
          setPath(
            settingsHubPath(
              'integrations',
              hubSubTabToLegacyTab('integrations', subTab),
              subTab
            )
          )
        }
      />
      <output>{shown().subTab}</output>
    </main>
  );
}

applyTheme(macroLightTheme);
render(() => <HubTabsFixture />, document.getElementById('root')!);

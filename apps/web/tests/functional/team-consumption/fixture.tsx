import '../../../src/index.css';
import {
  SettingsPage,
  SettingsSheetContext,
} from '@app/features/settings/primitives';
import { TeamConsumption } from '@app/features/settings/TeamConsumption';
import { macroDarkTheme } from '@app/features/theme/themes/rox-dark';
import { macroLightTheme } from '@app/features/theme/themes/rox-light';
import { applyTheme } from '@app/features/theme/utils/themeUtils';
import { setInterfaceLanguage } from '@app/lib/i18n';
import { queryClient } from '@queries/client';
import { QueryClientProvider } from '@tanstack/solid-query';
import { render } from 'solid-js/web';

const params = new URLSearchParams(window.location.search);
const phone = params.has('phone');

setInterfaceLanguage(params.get('lang') === 'ru' ? 'ru' : 'en');
applyTheme((params.has('dark') ? macroDarkTheme : macroLightTheme).id);

const root = document.getElementById('root');
if (!root) throw new Error('Missing fixture root');
// The report comes over HTTP, which the spec answers with invented data.
render(
  () => (
    <QueryClientProvider client={queryClient}>
      <SettingsSheetContext.Provider value={phone}>
        <main class="h-dvh bg-panel text-ink">
          <SettingsPage title="Members">
            <TeamConsumption teamId="team-1" />
          </SettingsPage>
        </main>
      </SettingsSheetContext.Provider>
    </QueryClientProvider>
  ),
  root
);

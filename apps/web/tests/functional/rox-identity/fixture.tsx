import '../../../src/index.css';
import { RoxMaterialSettings } from '@app/features/settings/components/rox-material-settings';
import { SettingsCard } from '@app/features/settings/primitives';
import { DEFAULT_LIGHT_THEME } from '@app/features/theme/constants';
import { applyTheme } from '@app/features/theme/utils/themeUtils';
import { Language, setInterfaceLanguage } from '@app/lib/i18n';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { render } from 'solid-js/web';

const root = document.getElementById('root');
if (root) {
  document.documentElement.dataset.touchDevice = String(isTouchDevice());
  applyTheme(DEFAULT_LIGHT_THEME);
  setInterfaceLanguage(Language.en);
  render(
    () => (
      <main class="max-w-xl mx-auto p-2">
        <SettingsCard class="@container">
          <RoxMaterialSettings />
        </SettingsCard>
      </main>
    ),
    root
  );
}

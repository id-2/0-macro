// Previous release 0.1.0 web module of `rox.russian-glossary` (rollback target).
import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
} from '@macro-inc/extension-sdk';
import { CompareCard, GlossaryPanel, SettingsPage } from '../views';
import manifest from './rox-extension.json';

async function openLookup(host: Host): Promise<void> {
  await host.ui.open('glossary-panel');
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    glossaryPanel: GlossaryPanel,
    compareCard: CompareCard as Handler,
    openLookup,
    settingsPage: SettingsPage,
  },
  async diagnose(host) {
    return host.settings.get<boolean>('enabled') === false
      ? [
          {
            code: 'disabled_by_setting',
            messageKey: 'diag_disabled_by_setting',
          },
        ]
      : [];
  },
});

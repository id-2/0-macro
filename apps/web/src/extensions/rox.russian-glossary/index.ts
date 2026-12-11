// Web module of `rox.russian-glossary` (0.1.1).
import {
  type Dispose,
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
} from '@macro-inc/extension-sdk';
import manifest from './rox-extension.json';
import { CompareCard, GlossaryPanel, SettingsPage } from './views';

const disposers: Dispose[] = [];

export function activeListenerCount(): number {
  return disposers.length;
}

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
  activate(host) {
    disposers.push(host.settings.onChange(() => {}));
  },
  deactivate() {
    while (disposers.length > 0) disposers.pop()?.();
  },
  async diagnose(host) {
    if (host.settings.get<boolean>('enabled') === false) {
      return [
        { code: 'disabled_by_setting', messageKey: 'diag_disabled_by_setting' },
      ];
    }
    return [];
  },
});

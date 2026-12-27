// Web module of `rox.agent-icons` (0.1.0).
import {
  defineExtension,
  type ExtensionManifest,
} from '@rox-one/extension-sdk';
import manifest from './rox-extension.json';
import { ProviderIconSlot, SettingsPage } from './views';

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    providerIconSlot: ProviderIconSlot,
    settingsPage: SettingsPage,
  },
});

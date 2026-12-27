// Web module of `rox.skills-matt-pocock` (0.1.0).
import {
  defineExtension,
  type ExtensionManifest,
} from '@rox-one/extension-sdk';
import manifest from './rox-extension.json';
import { SettingsPage } from './views';

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    settingsPage: SettingsPage,
  },
});

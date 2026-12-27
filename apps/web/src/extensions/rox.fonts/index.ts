// Web module of `rox.fonts` (0.1.0).
import {
  defineExtension,
  type ExtensionManifest,
  type StyleSlotHandler,
} from '@rox-one/extension-sdk';
import { buildTypographyTokens, readFontsSettings } from './model';
import manifest from './rox-extension.json';
import { SettingsPage } from './views';

const chatTypographyStyles: StyleSlotHandler = (host, _context) => {
  return buildTypographyTokens(readFontsSettings(host));
};

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    chatTypographyStyles,
    settingsPage: SettingsPage,
  },
});

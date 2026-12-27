// Web module of `rox.css-snippets` (0.1.0).
import {
  defineExtension,
  type ExtensionManifest,
  type StyleSlotHandler,
} from '@rox-one/extension-sdk';
import { buildSnippetTokens, readSnippetsSettings } from './model';
import manifest from './rox-extension.json';
import { SettingsPage } from './views';

const chatSnippetStyles: StyleSlotHandler = (host, _context) => {
  return buildSnippetTokens(readSnippetsSettings(host));
};

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    chatSnippetStyles,
    settingsPage: SettingsPage,
  },
});

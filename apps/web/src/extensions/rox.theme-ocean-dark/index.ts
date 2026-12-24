// Web module of `rox.theme-ocean-dark` (0.1.0).
import {
  defineExtension,
  type ExtensionManifest,
} from '@rox-one/extension-sdk';
import manifest from './rox-extension.json';
import { PreviewPage } from './views';

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    previewPage: PreviewPage,
  },
});

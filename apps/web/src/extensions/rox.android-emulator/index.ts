import {
  defineExtension,
  type ExtensionManifest,
} from '@rox-one/extension-sdk';
import { resetAndroidEmuState } from './model';
import manifest from './rox-extension.json';
import { AndroidEmuPanel } from './views';

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    androidEmuPanel: AndroidEmuPanel,
  },
  deactivate() {
    resetAndroidEmuState();
  },
  async diagnose() {
    return [
      {
        code: 'executor_unavailable',
        messageKey: 'error_executor_unavailable',
      },
    ];
  },
});

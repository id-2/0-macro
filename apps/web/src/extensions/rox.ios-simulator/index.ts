import {
  defineExtension,
  type ExtensionManifest,
} from '@rox-one/extension-sdk';
import { resetIosSimState } from './model';
import manifest from './rox-extension.json';
import { IosSimPanel } from './views';

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    iosSimPanel: IosSimPanel,
  },
  deactivate() {
    resetIosSimState();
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

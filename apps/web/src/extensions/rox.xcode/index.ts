import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
} from '@rox-one/extension-sdk';
import { resetXcodeState } from './model';
import manifest from './rox-extension.json';
import { XcodePanel, XcodeStatusSlot } from './views';

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    xcodePanel: XcodePanel,
    xcodeStatusSlot: XcodeStatusSlot as Handler,
  },
  deactivate() {
    resetXcodeState();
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

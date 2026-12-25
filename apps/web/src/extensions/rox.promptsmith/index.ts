// Web module entry for `rox.promptsmith`.

import {
  defineExtension,
  type ExtensionManifest,
  type Host,
} from '@rox-one/extension-sdk';
import manifest from './rox-extension.json';
import { PromptsmithAccessoryView, resetPromptsmithRuntime } from './views';

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    promptsmithAccessory: PromptsmithAccessoryView,
  },
  activate() {},
  deactivate() {
    resetPromptsmithRuntime();
  },
  async diagnose(host: Host) {
    if (!host.permissions.has('messages.read')) {
      return [
        {
          code: 'permission_revoked',
          messageKey: 'error_permission_denied',
        },
      ];
    }
    return [];
  },
});

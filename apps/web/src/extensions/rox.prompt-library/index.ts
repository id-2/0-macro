// Web module entry for `rox.prompt-library`.

import {
  type ComposerSourceRequest,
  type ComposerSourceRow,
  defineExtension,
  type ExtensionManifest,
  type Host,
} from '@rox-one/extension-sdk';
import { buildSlashRows, loadPromptLibrary } from './model';
import manifest from './rox-extension.json';
import { PromptLibraryPanel, resetPromptLibraryRuntime } from './views';

async function querySlashPrompts(
  host: Host,
  request: ComposerSourceRequest
): Promise<readonly ComposerSourceRow[]> {
  if (!host.permissions.has('messages.read')) return [];
  const entries = await loadPromptLibrary(host);
  return buildSlashRows(entries, request.query);
}

async function openLibrary(host: Host): Promise<void> {
  await host.ui.open('library-panel');
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    querySlashPrompts,
    libraryPanel: PromptLibraryPanel,
    openLibrary,
  },
  activate() {},
  deactivate() {
    resetPromptLibraryRuntime();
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

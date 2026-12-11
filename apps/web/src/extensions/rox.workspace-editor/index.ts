import {
  type Dispose,
  defineExtension,
  type ExtensionManifest,
  type Host,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import manifest from './rox-extension.json';
import {
  WorkspaceBrowserPanel,
  WorkspaceEditorSettingsPage,
  WorkspaceFilesPanel,
} from './views';

const activeDisposers = new Set<Dispose>();

export function activeListenerCount(): number {
  return activeDisposers.size;
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    workspaceFilesPanel: WorkspaceFilesPanel,
    workspaceBrowserPanel: WorkspaceBrowserPanel,
    settingsPage: WorkspaceEditorSettingsPage,
    searchInFilesCommand: async (host: Host) => {
      if (!host.permissions.has('files.read')) {
        host.ui.toast('perm_files_read_reason');
        return;
      }
      await host.ui.open('workspace-files-panel');
    },
    goToFileCommand: async (host: Host) => {
      await host.ui.open('workspace-browser');
    },
    openInEditorAction: async (host: Host, objects: ObjectRef[]) => {
      const target = objects[0];
      if (!target) return;
      await host.ui.open('workspace-files-panel', target);
    },
  },
  activate(host: Host) {
    const dispose = host.permissions.onChange(() => {
      host.log.info('workspace_editor_permissions_changed');
    });
    activeDisposers.add(dispose);
  },
  deactivate() {
    for (const dispose of activeDisposers) {
      dispose();
    }
    activeDisposers.clear();
  },
  async diagnose(host: Host) {
    const problems: { code: string; messageKey: string }[] = [];
    if (!host.permissions.has('files.read')) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'perm_files_read_reason',
      });
    }
    return problems;
  },
});

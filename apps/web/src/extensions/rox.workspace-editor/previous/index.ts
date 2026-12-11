import {
  defineExtension,
  type ExtensionManifest,
  type Host,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import {
  WorkspaceBrowserPanel,
  WorkspaceEditorSettingsPage,
  WorkspaceFilesPanel,
} from '../views';
import previousManifest from './rox-extension.json';

/** Version 0.1.0 release module for update/rollback verification. */
export default defineExtension(
  previousManifest as unknown as ExtensionManifest,
  {
    handlers: {
      workspaceFilesPanel: WorkspaceFilesPanel,
      workspaceBrowserPanel: WorkspaceBrowserPanel,
      settingsPage: WorkspaceEditorSettingsPage,
      searchInFilesCommand: async (host: Host) => {
        await host.ui.open('workspace-files-panel');
      },
      goToFileCommand: async (host: Host) => {
        await host.ui.open('workspace-browser');
      },
      openInEditorAction: async (host: Host, objects: ObjectRef[]) => {
        if (objects[0]) await host.ui.open('workspace-files-panel', objects[0]);
      },
    },
    async diagnose(host: Host) {
      return host.permissions.has('files.read')
        ? []
        : [
            {
              code: 'permission_revoked',
              messageKey: 'perm_files_read_reason',
            },
          ];
    },
  }
);

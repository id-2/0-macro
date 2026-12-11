import {
  defineExtension,
  type ExtensionManifest,
  type Host,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import {
  MachineFilesPanel,
  MachineFilesSettingsPage,
  SessionFilesPanel,
} from '../views';
import previousManifest from './rox-extension.json';

/** Version 0.1.0 release module for update/rollback verification. */
export default defineExtension(
  previousManifest as unknown as ExtensionManifest,
  {
    handlers: {
      machineFilesPanel: MachineFilesPanel,
      sessionFilesPanel: SessionFilesPanel,
      settingsPage: MachineFilesSettingsPage,
      openFileAction: async (host: Host, objects: ObjectRef[]) => {
        const file = objects[0];
        if (file) await host.ui.open('machine-files', file);
      },
      renameFileAction: async (host: Host) => {
        host.ui.toast('toast_renamed');
      },
      sendToAgentAction: async (host: Host) => {
        host.ui.toast('toast_attached_to_agent');
      },
      openMachineFilesCommand: async (host: Host) => {
        await host.ui.open('machine-files');
      },
    },
    async diagnose(host: Host) {
      return host.permissions.has('files.read')
        ? []
        : [{ code: 'permission_revoked', messageKey: 'error_grant_revoked' }];
    },
  }
);

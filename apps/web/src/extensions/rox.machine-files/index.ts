import {
  type Dispose,
  defineExtension,
  type ExtensionManifest,
  type Host,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import {
  attachFileToSession,
  saveLastFolder,
  validateEntryName,
} from './model';
import manifest from './rox-extension.json';
import {
  MachineFilesPanel,
  MachineFilesSettingsPage,
  SessionFilesPanel,
} from './views';

const activeDisposers = new Set<Dispose>();

export function activeListenerCount(): number {
  return activeDisposers.size;
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    machineFilesPanel: MachineFilesPanel,
    sessionFilesPanel: SessionFilesPanel,
    settingsPage: MachineFilesSettingsPage,
    openFileAction: async (host: Host, objects: ObjectRef[]) => {
      const file = objects[0];
      if (!file) return;
      if (!host.permissions.has('files.read')) {
        host.ui.toast('error_grant_revoked');
        return;
      }
      await host.ui.open('machine-files', file);
    },
    renameFileAction: async (host: Host, objects: ObjectRef[]) => {
      const file = objects[0];
      if (!file) return;
      if (!host.permissions.has('files.write')) {
        host.ui.toast('error_grant_revoked');
        return;
      }
      if (!validateEntryName(file.title)) {
        host.ui.toast('error_invalid_name');
        return;
      }
      await saveLastFolder(host, 'active', '');
      host.ui.toast('toast_renamed');
    },
    sendToAgentAction: async (host: Host, objects: ObjectRef[]) => {
      const file = objects[0];
      if (!file || file.type !== 'file') return;
      await attachFileToSession(
        host,
        file as ObjectRef<'file'>,
        'active-session',
        1
      );
    },
    openMachineFilesCommand: async (host: Host) => {
      await host.ui.open('machine-files');
    },
  },
  activate(host: Host) {
    const disposePerm = host.permissions.onChange(() => {
      host.log.info('permissions_changed');
    });
    activeDisposers.add(disposePerm);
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
        messageKey: 'error_grant_revoked',
      });
    }
    if (!host.permissions.has('sessions.write')) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'perm_sessions_write_reason',
      });
    }
    return problems;
  },
});

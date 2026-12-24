import {
  type Dispose,
  defineExtension,
  type ExtensionManifest,
  type Host,
} from '@rox-one/extension-sdk';
import manifest from './rox-extension.json';
import { WorkspacesPanel } from './views';

const disposers = new Set<Dispose>();

async function openWorkspaces(host: Host): Promise<void> {
  await host.ui.open('workspaces-panel');
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    workspacesPanel: WorkspacesPanel,
    openWorkspaces,
  },
  activate(host: Host) {
    disposers.add(
      host.permissions.onChange(() => {
        host.log.info('workspaces_permissions_changed');
      })
    );
  },
  deactivate() {
    for (const dispose of disposers) {
      dispose();
    }
    disposers.clear();
  },
  async diagnose(host: Host) {
    const problems: { code: string; messageKey: string }[] = [];
    if (!host.permissions.has('projects.read')) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'perm_projects_read_reason',
      });
    }
    return problems;
  },
});

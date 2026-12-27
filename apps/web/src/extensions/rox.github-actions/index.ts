import {
  type Dispose,
  defineExtension,
  type ExtensionManifest,
  type Host,
} from '@rox-one/extension-sdk';
import manifest from './rox-extension.json';
import { ActionsPanel, ActionsThreadRow } from './views';

const disposers = new Set<Dispose>();

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    actionsPanel: ActionsPanel,
    actionsThreadRow: ActionsThreadRow,
  },
  activate(host: Host) {
    disposers.add(
      host.permissions.onChange(() => {
        host.log.info('github_actions_permissions_changed');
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
    if (!host.permissions.has('sessions.read')) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'perm_sessions_read_reason',
      });
    }
    if (!host.permissions.has('network.connect')) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'perm_network_connect_reason',
      });
    }
    return problems;
  },
});

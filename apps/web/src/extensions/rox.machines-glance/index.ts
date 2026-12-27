import {
  type Dispose,
  defineExtension,
  type ExtensionManifest,
  type Host,
} from '@rox-one/extension-sdk';
import manifest from './rox-extension.json';
import { FleetPanel, FleetStatus } from './views';

const disposers = new Set<Dispose>();

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    fleetPanel: FleetPanel,
    fleetStatus: FleetStatus,
  },
  activate(host: Host) {
    disposers.add(
      host.permissions.onChange(() => {
        host.log.info('machines_glance_permissions_changed');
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
    if (!host.permissions.has('process.launch')) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'perm_process_launch_reason',
      });
    }
    return problems;
  },
});

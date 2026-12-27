// Web module for `rox.forage`.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
} from '@rox-one/extension-sdk';
import manifestJson from './rox-extension.json';
import { ForageCiteDirectiveSlot, ForagePanel } from './views';

const manifest = manifestJson as unknown as ExtensionManifest;

export {
  buildSnapshotDiff,
  DEFAULT_CRAWLS,
  DEFAULT_SNAPSHOTS,
  isSafeHttpsUrl,
} from './model';
export { ForageCiteDirectiveSlot, ForagePanel } from './views';

export default defineExtension(manifest, {
  handlers: {
    foragePanel: ForagePanel,
    renderForageCiteDirective: ForageCiteDirectiveSlot as Handler,
  },
  async diagnose(host: Host) {
    const issues: { code: string; messageKey: string }[] = [];
    if (!host.permissions.has('messages.read')) {
      issues.push({
        code: 'permission_revoked',
        messageKey: 'diag_missing_messages_read',
      });
    }
    if (!host.permissions.has('network.connect')) {
      issues.push({
        code: 'permission_revoked',
        messageKey: 'diag_missing_network_connect',
      });
    }
    return issues;
  },
});

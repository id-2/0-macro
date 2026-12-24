// Web module for `rox.evolve`.

import {
  defineExtension,
  type ExtensionManifest,
  type Host,
} from '@rox-one/extension-sdk';
import manifestJson from './rox-extension.json';
import { EvolvePanel } from './views';

const manifest = manifestJson as unknown as ExtensionManifest;

export { applyCandidateDecision, DEFAULT_EVOLVE_STATE } from './model';
export { EvolvePanel } from './views';

export default defineExtension(manifest, {
  handlers: {
    evolvePanel: EvolvePanel,
  },
  async diagnose(host: Host) {
    const issues: { code: string; messageKey: string }[] = [];
    if (!host.permissions.has('memory.read')) {
      issues.push({
        code: 'permission_revoked',
        messageKey: 'diag_missing_memory_read',
      });
    }
    if (!host.permissions.has('memory.write')) {
      issues.push({
        code: 'permission_revoked',
        messageKey: 'diag_missing_memory_write',
      });
    }
    return issues;
  },
});

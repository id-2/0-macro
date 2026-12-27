// Web module for `rox.harness`.

import {
  defineExtension,
  type ExtensionManifest,
  type Host,
} from '@rox-one/extension-sdk';
import manifestJson from './rox-extension.json';
import { HarnessPanel } from './views';

const manifest = manifestJson as unknown as ExtensionManifest;

export {
  DEFAULT_CAPABILITIES,
  DEFAULT_SCORECARD,
  scorePercent,
} from './model';
export { HarnessPanel } from './views';

export default defineExtension(manifest, {
  handlers: {
    harnessPanel: HarnessPanel,
  },
  async diagnose(host: Host) {
    const issues: { code: string; messageKey: string }[] = [];
    if (!host.permissions.has('runtimes.read')) {
      issues.push({
        code: 'permission_revoked',
        messageKey: 'diag_missing_runtimes_read',
      });
    }
    if (!host.permissions.has('sessions.read')) {
      issues.push({
        code: 'permission_revoked',
        messageKey: 'diag_missing_sessions_read',
      });
    }
    return issues;
  },
});

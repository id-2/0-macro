// Web module for `rox.advisor`.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
} from '@rox-one/extension-sdk';
import manifestJson from './rox-extension.json';
import { AdvisorApprovalSlot, AdvisorPanel } from './views';

const manifest = manifestJson as unknown as ExtensionManifest;

export {
  countOpenBlockers,
  DEFAULT_FINDINGS,
  filterFindings,
} from './model';
export { AdvisorApprovalSlot, AdvisorPanel } from './views';

export default defineExtension(manifest, {
  handlers: {
    advisorPanel: AdvisorPanel,
    advisorApprovalSlot: AdvisorApprovalSlot as Handler,
  },
  async diagnose(host: Host) {
    return host.permissions.has('sessions.read')
      ? []
      : [
          {
            code: 'permission_revoked',
            messageKey: 'diag_missing_sessions_read',
          },
        ];
  },
});

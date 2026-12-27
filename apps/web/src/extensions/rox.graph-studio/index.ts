// Web module for `rox.graph-studio`.

import {
  defineExtension,
  type ExtensionManifest,
  type Host,
} from '@rox-one/extension-sdk';
import manifestJson from './rox-extension.json';
import { StudioPanel } from './views';

const manifest = manifestJson as unknown as ExtensionManifest;

export {
  computeGraphLayout,
  DEFAULT_GRAPH,
  validateWorkflowGraph,
} from './model';
export { StudioPanel } from './views';

export default defineExtension(manifest, {
  handlers: {
    studioPanel: StudioPanel,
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

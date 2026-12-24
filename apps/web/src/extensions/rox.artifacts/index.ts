// Web module entry for `rox.artifacts`.

import {
  defineExtension,
  type ExtensionManifest,
  type Host,
} from '@rox-one/extension-sdk';
import manifest from './rox-extension.json';
import { ArtifactsMetaSlot, ArtifactsPanel } from './views';

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    artifactsPanel: ArtifactsPanel,
    artifactsMeta: ArtifactsMetaSlot,
  },
  activate() {},
  deactivate() {},
  async diagnose(host: Host) {
    if (!host.permissions.has('messages.read')) {
      return [
        {
          code: 'permission_revoked',
          messageKey: 'error_permission_denied',
        },
      ];
    }
    return [];
  },
});

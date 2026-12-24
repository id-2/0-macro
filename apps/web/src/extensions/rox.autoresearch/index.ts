// Web module for `rox.autoresearch`.

import {
  defineExtension,
  type ExtensionManifest,
  type Host,
} from '@rox-one/extension-sdk';
import manifestJson from './rox-extension.json';
import { StudyPanel } from './views';

const manifest = manifestJson as unknown as ExtensionManifest;

export {
  bestKeptValue,
  buildHarvestSummary,
  buildStudyChartData,
  DEFAULT_STUDY,
} from './model';
export { StudyPanel } from './views';

export default defineExtension(manifest, {
  handlers: {
    studyPanel: StudyPanel,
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

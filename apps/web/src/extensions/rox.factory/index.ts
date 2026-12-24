// Web module for `rox.factory`.

import {
  defineExtension,
  type ExtensionManifest,
  type Host,
} from '@rox-one/extension-sdk';
import manifestJson from './rox-extension.json';
import { FactoryPanel } from './views';

const manifest = manifestJson as unknown as ExtensionManifest;

export {
  DEFAULT_FACTORY_STATE,
  FACTORY_ROLES,
  filterFactoryTasks,
  groupTasksByRole,
} from './model';
export { FactoryPanel } from './views';

export default defineExtension(manifest, {
  handlers: {
    factoryPanel: FactoryPanel,
  },
  async diagnose(host: Host) {
    const issues: { code: string; messageKey: string }[] = [];
    if (!host.permissions.has('tasks.read')) {
      issues.push({
        code: 'permission_revoked',
        messageKey: 'diag_missing_tasks_read',
      });
    }
    if (!host.permissions.has('tasks.write')) {
      issues.push({
        code: 'permission_revoked',
        messageKey: 'diag_missing_tasks_write',
      });
    }
    return issues;
  },
});

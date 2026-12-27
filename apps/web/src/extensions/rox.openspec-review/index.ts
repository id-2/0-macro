// Web module of `rox.openspec-review` (0.1.0).
import {
  defineExtension,
  type ExtensionManifest,
  type Host,
  type ObjectRef,
} from '@rox-one/extension-sdk';
import manifest from './rox-extension.json';
import { OpenspecPanel } from './views';

export { OpenspecPanel } from './views';

async function reviewSpec(host: Host, objects: ObjectRef[]): Promise<void> {
  const first = objects[0];
  if (!first) return;
  await host.ui.open('openspec-panel', first);
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    openspecPanel: OpenspecPanel,
    reviewSpec,
  },
  async diagnose(host) {
    const problems: { code: string; messageKey: string }[] = [];
    if (!host.permissions.has('documents.read')) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'diag_missing_documents_read',
      });
    }
    if (!host.permissions.has('documents.write')) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'diag_missing_documents_write',
      });
    }
    if (!host.permissions.has('projects.read')) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'diag_missing_projects_read',
      });
    }
    return problems;
  },
});

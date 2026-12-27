// Web module of `rox.references`.
import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
} from '@rox-one/extension-sdk';
import manifestJson from './rox-extension.json';
import { ReferencesInspector, ReferencesPanel } from './views';

const manifest = manifestJson as unknown as ExtensionManifest;

export {
  createReferenceRecord,
  filterReferences,
  isAllowedReferenceUrl,
  type ReferenceItem,
  validateHttpsImageUrl,
} from './model';
export { ReferencesInspector, ReferencesPanel } from './views';

export default defineExtension(manifest, {
  handlers: {
    referencesPanel: ReferencesPanel as Handler,
    referencesInspector: ReferencesInspector as Handler,
  },
  async diagnose(host) {
    const issues: { code: string; messageKey: string }[] = [];
    if (!host.permissions.has('projects.read')) {
      issues.push({
        code: 'missing_projects_read',
        messageKey: 'diag_missing_projects_read',
      });
    }
    if (!host.permissions.has('documents.read')) {
      issues.push({
        code: 'missing_documents_read',
        messageKey: 'diag_missing_documents_read',
      });
    }
    return issues;
  },
});

// Web module of `rox.doc-review` (0.1.0).
import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
} from '@rox-one/extension-sdk';
import manifest from './rox-extension.json';
import { DocReviewAction, DocReviewPanel } from './views';

export { DocReviewAction, DocReviewPanel } from './views';

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    docReviewPanel: DocReviewPanel,
    docReviewAction: DocReviewAction as Handler,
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
    if (!host.permissions.has('attachments.read')) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'diag_missing_attachments_read',
      });
    }
    return problems;
  },
});

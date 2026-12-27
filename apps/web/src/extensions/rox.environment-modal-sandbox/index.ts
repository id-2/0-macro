// Web module of `rox.environment-modal-sandbox`.

import {
  defineExtension,
  type ExtensionManifest,
  type Host,
} from '@rox-one/extension-sdk';
import { isValidOptionalModalSecretRef } from './model';
import manifest from './rox-extension.json';
import { ModalPanel } from './views';

export { ModalPanel };

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    modalPanel: ModalPanel,
  },
  async diagnose(host: Host) {
    const issues: { code: string; messageKey: string }[] = [];
    if (!host.permissions.has('sessions.read')) {
      issues.push({
        code: 'permission_revoked',
        messageKey: 'diag_sessions_read_missing',
      });
    }
    if (
      !host.permissions.has('network.connect') ||
      !host.permissions.has('secrets.use')
    ) {
      issues.push({
        code: 'permission_missing',
        messageKey: 'diag_modal_permissions_missing',
      });
    }
    const rawRef = String(host.settings.get<string>('modal-secret-ref') ?? '');
    if (!isValidOptionalModalSecretRef(rawRef)) {
      issues.push({
        code: 'invalid_secret_ref',
        messageKey: 'diag_raw_secret_rejected',
      });
    }
    return issues;
  },
});

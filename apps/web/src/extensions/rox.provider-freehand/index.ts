// Web module of `rox.provider-freehand`.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
} from '@rox-one/extension-sdk';
import { isValidFreehandExecutable, isValidProtocolVersion } from './model';
import manifest from './rox-extension.json';
import { FreehandPanel, ProviderIconSlot } from './views';

export { FreehandPanel, ProviderIconSlot };

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    providerIconSlot: ProviderIconSlot as Handler,
    freehandPanel: FreehandPanel,
  },
  async diagnose(host: Host) {
    const issues: { code: string; messageKey: string }[] = [];
    if (!host.permissions.has('sessions.read')) {
      issues.push({
        code: 'permission_revoked',
        messageKey: 'diag_sessions_read_missing',
      });
    }
    if (!host.permissions.has('process.launch')) {
      issues.push({
        code: 'permission_revoked',
        messageKey: 'diag_process_launch_missing',
      });
    }
    const exe = String(
      host.settings.get<string>('executable-path') ?? 'freehand'
    );
    if (!isValidFreehandExecutable(exe)) {
      issues.push({
        code: 'invalid_setting',
        messageKey: 'diag_executable_invalid',
      });
    }
    const protocol = String(
      host.settings.get<string>('acp-protocol-version') ?? '1'
    );
    if (!isValidProtocolVersion(protocol)) {
      issues.push({
        code: 'invalid_setting',
        messageKey: 'diag_protocol_invalid',
      });
    }
    return issues;
  },
});

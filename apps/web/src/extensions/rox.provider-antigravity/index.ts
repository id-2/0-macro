// Web module of `rox.provider-antigravity`.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
} from '@rox-one/extension-sdk';
import { isReasoningEffort, isValidAntigravityExecutable } from './model';
import manifest from './rox-extension.json';
import { AntigravityPanel, ProviderIconSlot } from './views';

export { AntigravityPanel, ProviderIconSlot };

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    providerIconSlot: ProviderIconSlot as Handler,
    antigravityPanel: AntigravityPanel,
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
    const exe = String(host.settings.get<string>('executable-path') ?? 'agy');
    if (!isValidAntigravityExecutable(exe)) {
      issues.push({
        code: 'invalid_setting',
        messageKey: 'diag_executable_invalid',
      });
    }
    const reasoning = String(
      host.settings.get<string>('reasoning-effort') ?? 'medium'
    );
    if (!isReasoningEffort(reasoning)) {
      issues.push({
        code: 'invalid_setting',
        messageKey: 'diag_reasoning_invalid',
      });
    }
    return issues;
  },
});

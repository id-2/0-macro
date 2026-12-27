// Web module of `rox.provider-pi`.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
} from '@rox-one/extension-sdk';
import { isCompactionStrategy, isValidPiExecutable } from './model';
import manifest from './rox-extension.json';
import { PiPanel, ProviderIconSlot } from './views';

export { PiPanel, ProviderIconSlot };

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    providerIconSlot: ProviderIconSlot as Handler,
    piPanel: PiPanel,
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
    const exe = String(host.settings.get<string>('executable-path') ?? 'pi');
    if (!isValidPiExecutable(exe)) {
      issues.push({
        code: 'invalid_setting',
        messageKey: 'diag_executable_invalid',
      });
    }
    const strategy = String(
      host.settings.get<string>('compaction-strategy') ?? 'auto'
    );
    if (!isCompactionStrategy(strategy)) {
      issues.push({
        code: 'invalid_setting',
        messageKey: 'diag_strategy_invalid',
      });
    }
    return issues;
  },
});

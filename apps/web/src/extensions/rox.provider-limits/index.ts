// Web module of `rox.provider-limits` (release 0.1.1).
// Adapted from MateoCerquetella/bb-plugins plugins/usage-tracker (MIT); notice in extensions/rox.provider-limits/NOTICE.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
} from '@rox-one/extension-sdk';
import { isValidSecretRef } from './model';
import manifest from './rox-extension.json';
import {
  LimitsFooterDisclosure,
  LimitsHeaderPill,
  LimitsPanel,
  SettingsPage,
} from './views';

export { LimitsFooterDisclosure, LimitsHeaderPill };

const listeners = new Set<() => void>();

async function refreshLimits(host: Host): Promise<void> {
  await host.storage.set('meta/last-refresh-requested', { at: Date.now() });
  host.ui.toast('ui_refresh_done');
}

export function activeListenerCount(): number {
  return listeners.size;
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    limitsPanel: LimitsPanel,
    limitsFooterDisclosure: LimitsFooterDisclosure as Handler,
    limitsHeaderPill: LimitsHeaderPill as Handler,
    refreshLimits,
    settingsPage: SettingsPage,
  },
  activate(host: Host) {
    const dispose = host.permissions.onChange(() => {
      host.log.info('permissions_changed');
    });
    listeners.add(dispose);
  },
  deactivate() {
    for (const dispose of listeners) dispose();
    listeners.clear();
  },
  async diagnose(host: Host) {
    const issues: { code: string; messageKey: string }[] = [];
    if (
      !host.permissions.has('connections.use') &&
      !host.permissions.has('network.connect')
    ) {
      issues.push({
        code: 'no_reading_permissions',
        messageKey: 'diag_no_permissions',
      });
    }
    const rawRef = String(host.settings.get('deepseek-secret-ref') ?? '');
    if (!isValidSecretRef(rawRef)) {
      issues.push({
        code: 'invalid_secret_ref',
        messageKey: 'diag_raw_secret_rejected',
      });
    }
    return issues;
  },
});

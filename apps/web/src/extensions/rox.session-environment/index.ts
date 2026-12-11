// Web module of `rox.session-environment` (release 0.1.1).
// Adapted from @deepseek-ai/dsh-client-ui-environment (MIT); notice in extensions/rox.session-environment/NOTICE.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { parseHostAllowlist, revokeAllSelections } from './model';
import manifest from './rox-extension.json';
import { EnvironmentPanel, HostsSettingsPage } from './views';

const listeners = new Set<() => void>();

async function chooseEnvironment(
  host: Host,
  objects: ObjectRef[]
): Promise<void> {
  const target = objects[0];
  if (!target) return;
  await host.ui.open('environment-row', target);
  host.ui.toast('ui_selected_toast');
}

export function activeListenerCount(): number {
  return listeners.size;
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    chooseEnvironment: chooseEnvironment as Handler,
    environmentPanel: EnvironmentPanel,
    hostsSettingsPage: HostsSettingsPage,
  },
  activate(host: Host) {
    const dispose = host.permissions.onChange(async () => {
      if (
        !host.permissions.has('network.connect') ||
        !host.permissions.has('process.launch')
      ) {
        await revokeAllSelections(host);
      }
    });
    listeners.add(dispose);
  },
  async deactivate(host: Host) {
    for (const dispose of listeners) dispose();
    listeners.clear();
    await revokeAllSelections(host);
  },
  async diagnose(host: Host) {
    const issues: { code: string; messageKey: string }[] = [];
    if (
      parseHostAllowlist(String(host.settings.get('allowed-hosts') ?? ''))
        .length === 0
    ) {
      issues.push({ code: 'no_allowed_hosts', messageKey: 'diag_no_hosts' });
    }
    if (
      !host.permissions.has('process.launch') ||
      !host.permissions.has('network.connect')
    ) {
      issues.push({
        code: 'missing_ssh_permissions',
        messageKey: 'diag_missing_ssh_perms',
      });
    }
    return issues;
  },
});

// Web module of `rox.agent-browser` (release 0.1.1).
// Adapted from get-bb/bb plugins/browser-automation (MIT); notice in extensions/rox.agent-browser/NOTICE.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type ObjectRef,
} from '@rox-one/extension-sdk';
import {
  type BrowserSessionRecord,
  markSessionControl,
  parseAllowedHosts,
  revokeAllSessions,
} from './model';
import manifest from './rox-extension.json';
import {
  BrowserPreviewCard,
  BrowserToolbarAction,
  SettingsPage,
} from './views';

const activeListeners = new Set<() => void>();

async function findSessionForAgent(
  host: Host,
  agentSessionId: string
): Promise<string | undefined> {
  const keys = await host.storage.list({ prefix: 'sessions/' });
  for (const key of keys) {
    const entry = await host.storage.get<BrowserSessionRecord>(key);
    if (
      entry &&
      entry.value.agentSessionId === agentSessionId &&
      entry.value.state === 'ready'
    ) {
      return entry.value.id;
    }
  }
  return undefined;
}

async function revokeControl(host: Host, objects: ObjectRef[]): Promise<void> {
  const target = objects[0];
  if (!target) return;
  const bid = await findSessionForAgent(host, target.id);
  if (bid) {
    await markSessionControl(host, bid, 'revoked');
  }
  host.ui.toast('ui_revoked_notice');
}

async function takeOver(host: Host, objects: ObjectRef[]): Promise<void> {
  const target = objects[0];
  if (!target) return;
  const bid = await findSessionForAgent(host, target.id);
  if (bid) {
    await markSessionControl(host, bid, 'user');
  }
  host.ui.toast('ui_takeover_notice');
}

async function revokeAll(host: Host): Promise<void> {
  await revokeAllSessions(host);
  host.ui.toast('ui_revoked_notice');
}

export function activeListenerCount(): number {
  return activeListeners.size;
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    browserPreviewCard: BrowserPreviewCard as Handler,
    browserToolbarAction: BrowserToolbarAction as Handler,
    revokeControl: revokeControl as Handler,
    takeOver: takeOver as Handler,
    revokeAll,
    settingsPage: SettingsPage,
  },
  activate(host: Host) {
    const dispose = host.permissions.onChange(async () => {
      if (!host.permissions.has('computer.control')) {
        await revokeAllSessions(host);
      }
    });
    activeListeners.add(dispose);
  },
  async deactivate(host: Host) {
    for (const dispose of activeListeners) dispose();
    activeListeners.clear();
    await revokeAllSessions(host);
  },
  async diagnose(host: Host) {
    const issues: { code: string; messageKey: string }[] = [];
    if (!host.permissions.has('computer.control')) {
      issues.push({
        code: 'missing_computer_control',
        messageKey: 'diag_missing_control',
      });
    }
    const hosts = parseAllowedHosts(
      String(host.settings.get('allowed-hosts') ?? '')
    );
    if (hosts.length === 0) {
      issues.push({
        code: 'empty_allowed_hosts',
        messageKey: 'diag_missing_hosts',
      });
    }
    return issues;
  },
});

// Web module of `rox.conversation-groups` (0.1.1).
import {
  type Dispose,
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { loadGroupsState, saveGroupsState } from './groups';
import manifest from './rox-extension.json';
import { GroupsRail, SettingsPage } from './views';

const disposers: Dispose[] = [];
const refreshListeners = new Set<() => void>();

export function activeListenerCount(): number {
  return disposers.length + refreshListeners.size;
}

async function runBulkAction(host: Host, objects: ObjectRef[]): Promise<void> {
  if (!host.permissions.has('sessions.write')) {
    host.ui.toast('error_no_permission');
    return;
  }
  host.log.info('bulk_action_invoked', { count: objects.length });
}

async function collapseAll(host: Host): Promise<void> {
  const current = await loadGroupsState(host);
  const allSectionIds = [
    'status:active',
    'status:waiting',
    'status:archived',
    ...current.customGroups.map((g) => `custom:${g.id}`),
  ];
  await saveGroupsState(host, { ...current, collapsedIds: allSectionIds });
}

async function onSessionUpdated(_host: Host, _event: HostEvent): Promise<void> {
  for (const fn of refreshListeners) fn();
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    groupsRail: GroupsRail as Handler,
    runBulkAction,
    collapseAll,
    settingsPage: SettingsPage,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  activate(host) {
    disposers.push(
      host.permissions.onChange(() => {
        for (const fn of refreshListeners) fn();
      })
    );
  },
  deactivate() {
    while (disposers.length > 0) disposers.pop()?.();
    refreshListeners.clear();
  },
  async diagnose(host) {
    const problems: { code: string; messageKey: string }[] = [];
    if (!host.permissions.has('sessions.read')) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'diag_missing_sessions_read',
      });
    }
    if (!host.permissions.has('sessions.write')) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'diag_missing_sessions_write',
      });
    }
    return problems;
  },
});

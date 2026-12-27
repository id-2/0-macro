// Web module of `rox.conversation-groups` (0.1.3).
import {
  type Dispose,
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
  type SidebarGroupHandler,
} from '@rox-one/extension-sdk';
import {
  loadGroupsState,
  projectSidebarGroups,
  saveGroupsState,
} from './groups';
import manifest from './rox-extension.json';
import { GroupsRail, SettingsPage } from './views';

const disposers: Dispose[] = [];
const refreshListeners = new Set<() => void>();
let pendingBulkSelection: string[] = [];

export function activeListenerCount(): number {
  return disposers.length + refreshListeners.size;
}

export function subscribeGroupsRefresh(listener: () => void): () => void {
  refreshListeners.add(listener);
  return () => {
    refreshListeners.delete(listener);
  };
}

export function notifyGroupsRefresh(): void {
  for (const fn of refreshListeners) fn();
}

export function setPendingBulkSelection(ids: readonly string[]): void {
  pendingBulkSelection = [...new Set(ids)];
  notifyGroupsRefresh();
}

export function consumePendingBulkSelection(): string[] {
  const copy = [...pendingBulkSelection];
  pendingBulkSelection = [];
  return copy;
}

async function runBulkAction(host: Host, objects: ObjectRef[]): Promise<void> {
  if (!host.permissions.has('sessions.write')) {
    host.ui.toast('error_no_permission');
    return;
  }
  setPendingBulkSelection(objects.map((o) => o.id));
  host.log.info('bulk_action_invoked', { count: objects.length });
  await host.ui.open('groups-rail');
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
  notifyGroupsRefresh();
}

async function onSessionUpdated(_host: Host, _event: HostEvent): Promise<void> {
  notifyGroupsRefresh();
}

const projectSidebarGroupsHandler: SidebarGroupHandler = (host, context) =>
  projectSidebarGroups(host, context, setPendingBulkSelection);

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    groupsRail: GroupsRail as Handler,
    runBulkAction,
    collapseAll,
    settingsPage: SettingsPage,
    onSessionUpdated: onSessionUpdated as Handler,
    projectSidebarGroups: projectSidebarGroupsHandler,
  },
  activate(host) {
    disposers.push(
      host.permissions.onChange(() => {
        notifyGroupsRefresh();
      })
    );
  },
  deactivate() {
    while (disposers.length > 0) disposers.pop()?.();
    refreshListeners.clear();
    pendingBulkSelection = [];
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

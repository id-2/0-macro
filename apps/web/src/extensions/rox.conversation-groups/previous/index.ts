// Previous release 0.1.0 web module of `rox.conversation-groups` (rollback target).
import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { loadGroupsState, saveGroupsState } from '../groups';
import { GroupsRail, SettingsPage } from '../views';
import manifest from './rox-extension.json';

async function runBulkAction(host: Host, objects: ObjectRef[]): Promise<void> {
  host.log.info('bulk_v010', { count: objects.length });
}

async function collapseAll(host: Host): Promise<void> {
  const current = await loadGroupsState(host);
  await saveGroupsState(host, {
    ...current,
    collapsedIds: ['status:active', 'status:archived'],
  });
}

async function onSessionUpdated(
  _host: Host,
  _event: HostEvent
): Promise<void> {}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    groupsRail: GroupsRail as Handler,
    runBulkAction,
    collapseAll,
    settingsPage: SettingsPage,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  async diagnose(host) {
    return host.permissions.has('sessions.read')
      ? []
      : [
          {
            code: 'permission_revoked',
            messageKey: 'diag_missing_sessions_read',
          },
        ];
  },
});

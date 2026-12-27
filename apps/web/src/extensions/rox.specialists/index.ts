// Clean-room web module of `rox.specialists` (0.1.3).
import {
  type Dispose,
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
} from '@rox-one/extension-sdk';
import manifest from './rox-extension.json';
import {
  clearSpecialistsRefreshListeners,
  notifySpecialistsRefresh,
  refreshListenerCount,
  subscribeSpecialistsRefresh,
} from './specialists';
import { SettingsPage, SpecialistHeaderBadge, SpecialistsRail } from './views';

const disposers: Dispose[] = [];

export { subscribeSpecialistsRefresh };

export function activeListenerCount(): number {
  return disposers.length + refreshListenerCount();
}

async function assignSpecialist(
  host: Host,
  objects: ObjectRef[]
): Promise<void> {
  if (!objects[0]) return;
  await host.ui.open('specialists-rail', objects[0]);
}

async function newSpecialist(host: Host): Promise<void> {
  await host.ui.open('specialists-rail');
}

async function onSessionUpdated(
  _host: Host,
  event: HostEvent<{ sessionId?: string }>
): Promise<void> {
  notifySpecialistsRefresh(event.payload.sessionId);
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    specialistsRail: SpecialistsRail as Handler,
    specialistBadge: SpecialistHeaderBadge as Handler,
    assignSpecialist,
    newSpecialist,
    settingsPage: SettingsPage,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  activate(host) {
    disposers.push(
      host.permissions.onChange(() => {
        if (!host.permissions.has('sessions.read')) {
          host.log.warn('specialists_missing_sessions_read');
        }
      })
    );
  },
  deactivate() {
    while (disposers.length > 0) disposers.pop()?.();
    clearSpecialistsRefreshListeners();
  },
  async diagnose(host) {
    if (!host.permissions.has('sessions.read')) {
      return [
        {
          code: 'permission_revoked',
          messageKey: 'diag_missing_sessions_read',
        },
      ];
    }
    return [];
  },
});

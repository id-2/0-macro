// Clean-room web module of `rox.specialists` (0.1.1).
import {
  type Dispose,
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import manifest from './rox-extension.json';
import { SettingsPage, SpecialistsRail } from './views';

const disposers: Dispose[] = [];
const sessionListeners = new Set<(sessionId: string) => void>();

export function activeListenerCount(): number {
  return disposers.length + sessionListeners.size;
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
  if (!event.payload.sessionId) return;
  for (const fn of sessionListeners) fn(event.payload.sessionId);
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    specialistsRail: SpecialistsRail as Handler,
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
    sessionListeners.clear();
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

// Previous release 0.1.0 clean-room web module of `rox.specialists` (rollback target).
import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { SettingsPage, SpecialistsRail } from '../views';
import manifest from './rox-extension.json';

async function assignSpecialist(
  host: Host,
  objects: ObjectRef[]
): Promise<void> {
  if (objects[0]) await host.ui.open('specialists-rail', objects[0]);
}

async function newSpecialist(host: Host): Promise<void> {
  await host.ui.open('specialists-rail');
}

async function onSessionUpdated(
  _host: Host,
  _event: HostEvent
): Promise<void> {}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    specialistsRail: SpecialistsRail as Handler,
    assignSpecialist,
    newSpecialist,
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

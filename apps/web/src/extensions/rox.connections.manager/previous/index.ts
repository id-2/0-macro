// Previous release (0.1.0) web entry of `rox.connections.manager`.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { diagnoseConnections } from '../model';
import { ConnectionsPage } from '../views';
import manifest from './rox-extension.json';

async function addServerCommand(host: Host): Promise<void> {
  host.ui.toast('action_add');
}

async function testConnectionAction(
  host: Host,
  objects: ObjectRef[]
): Promise<void> {
  if (objects.length === 0) return;
  host.ui.toast('action_test');
}

async function onSessionUpdated(
  _host: Host,
  _event: HostEvent
): Promise<void> {}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    connectionsPage: ConnectionsPage,
    addServerCommand,
    testConnectionAction,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  diagnose: diagnoseConnections,
});

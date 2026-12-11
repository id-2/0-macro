// Web module of `rox.connections.manager` v0.1.1 (D15).
// Adapted from @deepseek-ai/dsh-client-ui-connectors (MIT); notices in
// extensions/rox.connections.manager/NOTICE.

import {
  type Dispose,
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { diagnoseConnections } from './model';
import manifest from './rox-extension.json';
import { ConnectionsPage } from './views';

let permUnsub: Dispose | undefined;
const activeListeners = new Set<() => void>();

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

async function onSessionUpdated(_host: Host, _event: HostEvent): Promise<void> {
  for (const listener of activeListeners) listener();
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    connectionsPage: ConnectionsPage,
    addServerCommand,
    testConnectionAction,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  activate(host) {
    permUnsub = host.permissions.onChange(() => {
      for (const listener of activeListeners) listener();
    });
  },
  deactivate() {
    permUnsub?.();
    permUnsub = undefined;
    activeListeners.clear();
  },
  diagnose: diagnoseConnections,
});

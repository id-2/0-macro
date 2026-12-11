// Previous release `0.1.0` web module of `rox.work-cost` (rollback target).

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import {
  clearWorkCostListeners,
  notifyWorkCost,
  WorkCostCard,
  WorkCostPanel,
  WorkCostSettingsPage,
} from '../views';
import manifest from './rox-extension.json';

async function showCost(host: Host, objects: ObjectRef[]): Promise<void> {
  await host.ui.open('cost-panel', objects[0]);
}

async function onSessionUpdated(): Promise<void> {
  notifyWorkCost();
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    workCostPanel: WorkCostPanel,
    workCostCard: WorkCostCard as Handler,
    showCost: showCost as Handler,
    settingsPage: WorkCostSettingsPage,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  deactivate() {
    clearWorkCostListeners();
  },
  async diagnose(host: Host) {
    return host.permissions.has('sessions.read')
      ? []
      : [{ code: 'permission_revoked', messageKey: 'error_permission_denied' }];
  },
});

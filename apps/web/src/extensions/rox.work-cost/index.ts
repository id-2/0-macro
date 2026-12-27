// Web module of `rox.work-cost` 0.1.1 (current release).
// Adapted from `kalindudc/burn` (MIT); notices in `extensions/rox.work-cost/NOTICE`.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type ObjectRef,
} from '@rox-one/extension-sdk';
import manifest from './rox-extension.json';
import {
  clearWorkCostListeners,
  notifyWorkCost,
  WorkCostCard,
  WorkCostHeaderChip,
  WorkCostPanel,
  WorkCostSettingsPage,
  workCostBannerSource,
} from './views';

export { WorkCostHeaderChip, workCostBannerSource };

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
    workCostHeaderChip: WorkCostHeaderChip as Handler,
    workCostBannerSource: workCostBannerSource as Handler,
    showCost: showCost as Handler,
    settingsPage: WorkCostSettingsPage,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  activate() {},
  deactivate() {
    clearWorkCostListeners();
  },
  async diagnose(host: Host) {
    return host.permissions.has('sessions.read')
      ? []
      : [{ code: 'permission_revoked', messageKey: 'error_permission_denied' }];
  },
});

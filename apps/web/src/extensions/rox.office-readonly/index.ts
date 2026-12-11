// Web module of `rox.office-readonly` (D23, release 0.1.1).
// Adapted from @deepseek-ai/dsh-office-frame-forwarding-bundle (MIT); notice in extensions/rox.office-readonly/NOTICE.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { ReadonlyViewerRegistry } from './model';
import manifest from './rox-extension.json';
import { OfficeSettingsPage, OfficeViewerPanel } from './views';

export const viewerRegistry = new ReadonlyViewerRegistry();
const listeners = new Set<() => void>();

async function openReadonly(host: Host, objects: ObjectRef[]): Promise<void> {
  if (
    !host.permissions.has('documents.read') &&
    !host.permissions.has('files.read')
  ) {
    host.ui.toast('error_permission');
    return;
  }
  const target = objects[0];
  if (!target) return;
  viewerRegistry.registerTab(target.id, {});
  await host.ui.open('office-viewer', target);
}

async function openLocalFile(host: Host): Promise<void> {
  if (!host.permissions.has('files.read')) {
    host.ui.toast('error_permission');
    return;
  }
  await host.ui.open('office-viewer');
}

export function activeListenerCount(): number {
  return listeners.size;
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    openReadonly: openReadonly as Handler,
    officeViewerPanel: OfficeViewerPanel,
    openLocalFile,
    officeSettingsPage: OfficeSettingsPage,
  },
  activate(host: Host) {
    const dispose = host.permissions.onChange(() => {
      if (
        !host.permissions.has('documents.read') &&
        !host.permissions.has('files.read')
      ) {
        viewerRegistry.closeAll();
      }
    });
    listeners.add(dispose);
  },
  deactivate() {
    viewerRegistry.closeAll();
    for (const dispose of listeners) dispose();
    listeners.clear();
  },
  async diagnose(host: Host) {
    const issues: { code: string; messageKey: string }[] = [];
    if (
      !host.permissions.has('documents.read') &&
      !host.permissions.has('files.read')
    ) {
      issues.push({
        code: 'missing_read_permission',
        messageKey: 'diag_no_read_permission',
      });
    }
    return issues;
  },
});

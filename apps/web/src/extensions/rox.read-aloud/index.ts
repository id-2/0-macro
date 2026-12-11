// Web module of `rox.read-aloud` (D22, release 0.1.1).
// Adapted from @deepseek-ai/dsh-read-aloud-bundle (MIT); notice in extensions/rox.read-aloud/NOTICE.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { ReadAloudController } from './model';
import manifest from './rox-extension.json';
import { ReadAloudSettingsPage } from './views';

export const activeReader = new ReadAloudController();
const listeners = new Set<() => void>();

async function readMessage(host: Host, objects: ObjectRef[]): Promise<void> {
  if (!host.permissions.has('messages.read')) {
    host.ui.toast('error_permission');
    return;
  }
  const target = objects[0];
  if (!target) return;
  await host.storage.set('read-aloud/last-message', { messageId: target.id });
  host.ui.toast('ui_started');
}

async function stopReading(host: Host): Promise<void> {
  activeReader.stop();
  host.ui.toast('ui_stopped');
}

async function onSessionUpdated(
  _host: Host,
  event: HostEvent<{ status?: string }>
): Promise<void> {
  if (
    event.payload.status === 'closed' ||
    event.payload.status === 'switched'
  ) {
    activeReader.stop();
  }
}

export function activeListenerCount(): number {
  return listeners.size;
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    readMessage: readMessage as Handler,
    readAloudSettingsPage: ReadAloudSettingsPage,
    stopReading,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  activate(host: Host) {
    const dispose = host.permissions.onChange(() => {
      if (!host.permissions.has('messages.read')) {
        activeReader.stop();
      }
    });
    listeners.add(dispose);
  },
  deactivate() {
    activeReader.stop();
    for (const dispose of listeners) dispose();
    listeners.clear();
  },
  async diagnose(host: Host) {
    const issues: { code: string; messageKey: string }[] = [];
    if (!host.permissions.has('messages.read')) {
      issues.push({
        code: 'missing_messages_read',
        messageKey: 'diag_missing_message_read',
      });
    }
    return issues;
  },
});

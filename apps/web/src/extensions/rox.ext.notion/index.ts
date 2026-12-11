// Web module of `rox.ext.notion` v0.1.1 (D18).
// Adapted from @deepseek-ai/dsh-notion (MIT); notices in extensions/rox.ext.notion/NOTICE.

import {
  type Dispose,
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { diagnoseNotion } from './model';
import manifest from './rox-extension.json';
import { NotionPageCard, NotionSettingsPage } from './views';

let permUnsub: Dispose | undefined;

async function attachPageAction(
  host: Host,
  objects: ObjectRef[]
): Promise<void> {
  if (objects.length === 0) return;
  if (!host.permissions.has('connections.use')) {
    host.ui.toast('error_consent_revoked');
    return;
  }
  host.ui.toast('action_attach_page');
}

async function attachPageCommand(host: Host): Promise<void> {
  if (!host.permissions.has('connections.use')) {
    host.ui.toast('error_consent_revoked');
    return;
  }
  host.ui.toast('action_attach_page');
}

async function onSessionUpdated(
  _host: Host,
  _event: HostEvent
): Promise<void> {}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    attachPageAction,
    attachPageCommand,
    pageCard: NotionPageCard as Handler,
    notionSettings: NotionSettingsPage,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  activate(host) {
    permUnsub = host.permissions.onChange(() => {});
  },
  deactivate() {
    permUnsub?.();
    permUnsub = undefined;
  },
  diagnose: diagnoseNotion,
});

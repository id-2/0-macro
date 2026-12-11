// Web module of `rox.connector.tencent-docs` v0.1.1 (D29).
// Adapted from @deepseek-ai/dsh-tencent-docs (MIT); notices in
// extensions/rox.connector.tencent-docs/NOTICE.

import {
  type Dispose,
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
} from '@macro-inc/extension-sdk';
import { diagnoseTencentDocs } from './model';
import manifest from './rox-extension.json';
import { TencentDocsCard, TencentDocsSettingsPage } from './views';

let permUnsub: Dispose | undefined;

async function openAccountCommand(host: Host): Promise<void> {
  host.ui.toast('action_connect');
}

async function onSessionUpdated(
  _host: Host,
  _event: HostEvent
): Promise<void> {}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    accountSettings: TencentDocsSettingsPage,
    openAccountCommand,
    docsCard: TencentDocsCard as Handler,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  activate(host) {
    permUnsub = host.permissions.onChange(() => {});
  },
  deactivate() {
    permUnsub?.();
    permUnsub = undefined;
  },
  diagnose: diagnoseTencentDocs,
});

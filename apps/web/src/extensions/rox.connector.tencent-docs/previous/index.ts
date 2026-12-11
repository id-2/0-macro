// Previous release (0.1.0) web entry of `rox.connector.tencent-docs`.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
} from '@macro-inc/extension-sdk';
import { diagnoseTencentDocs } from '../model';
import { TencentDocsCard, TencentDocsSettingsPage } from '../views';
import manifest from './rox-extension.json';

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
  diagnose: diagnoseTencentDocs,
});

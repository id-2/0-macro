// Web module of `rox.side-chat` (v0.1.1, D03).
// Server handlers run in `crates/extension_packages/src/side_chat`.
// Adapted from @deepseek-ai/dsh-client-ui-sidechat (MIT, rev da0d9842).

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { deleteExtensionData } from './model';
import { closeRefresh, openRefresh, publishRefresh } from './refresh';
import manifest from './rox-extension.json';
import { SettingsPage, SideListPanel, SidePanePanel } from './views';

async function runSideCommand(host: Host): Promise<void> {
  await host.ui.open('side-pane');
}

async function branchHereAction(
  host: Host,
  objects: ObjectRef[]
): Promise<void> {
  const target = objects[0];
  await host.ui.open('side-pane', target);
}

function onSessionUpdated(
  _host: Host,
  event: HostEvent<{ sessionId?: string }>
): void {
  if (typeof event.payload.sessionId === 'string') {
    publishRefresh(event.payload.sessionId);
  }
}

export async function diagnose(
  host: Host
): Promise<{ code: string; messageKey: string }[]> {
  const problems: { code: string; messageKey: string }[] = [];
  if (
    !host.permissions.has('sessions.read') ||
    !host.permissions.has('sessions.start')
  ) {
    problems.push({
      code: 'permission_revoked',
      messageKey: 'error_permission_denied',
    });
  }
  const rows = host.settings.get<number>('list-visible-rows');
  const maxLinks = host.settings.get<number>('max-links-per-source');
  if (
    typeof rows !== 'number' ||
    rows < 1 ||
    rows > 25 ||
    typeof maxLinks !== 'number' ||
    maxLinks < 1 ||
    maxLinks > 100
  ) {
    problems.push({
      code: 'invalid_input',
      messageKey: 'error_invalid_settings',
    });
  }
  return problems;
}

export { deleteExtensionData };

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    runSideCommand,
    branchHereAction,
    sidePanePanel: SidePanePanel as Handler,
    sideListPanel: SideListPanel,
    settingsPage: SettingsPage,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  activate() {
    openRefresh();
  },
  deactivate() {
    closeRefresh();
  },
  diagnose,
});

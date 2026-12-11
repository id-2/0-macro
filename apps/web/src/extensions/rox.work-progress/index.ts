// Web module of `rox.work-progress` (current release). Web handlers only: the
// three agent tools, the server event handler and the report timer run in
// crates/extension_packages/src/work_progress. The host registers every
// contribution from rox-extension.json; this module registers nothing itself.
//
// Adapted from @deepseek-ai/dsh-timeline (MIT); notices in
// extensions/rox.work-progress/NOTICE.md.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
} from '@macro-inc/extension-sdk';
import { closeRefresh, openRefresh, publishRefresh } from './refresh';
import manifest from './rox-extension.json';
import { ProgressCard, ProgressPanel, SettingsPage } from './views';

/** Sessions the panel was auto-opened for in this activation. */
const autoOpened = new Set<string>();

async function openPanel(host: Host): Promise<void> {
  await host.ui.open('progress');
}

/** `session.updated` in the tab: refresh open panels; open the panel once per session when enabled. */
async function onSessionUpdated(
  host: Host,
  event: HostEvent<{ sessionId?: string; status?: string }>
): Promise<void> {
  const sessionId = event.payload.sessionId;
  if (sessionId === undefined) return;
  const listening = publishRefresh(sessionId);
  if (
    listening > 0 ||
    autoOpened.has(sessionId) ||
    host.settings.get<boolean>('auto-open') !== true
  )
    return;
  if (event.subject?.type !== 'agent-session') return;
  const meta = await host.storage.get(`meta/${sessionId}`);
  if (meta === undefined || host.context.signal.aborted) return;
  autoOpened.add(sessionId);
  await host.ui.open('progress', event.subject);
}

// A JSON import widens literal fields, so the manifest is typed by its schema
// here; the build validator (`ModuleExports.web`) checks the handler names.
export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    progressPanel: ProgressPanel,
    progressCard: ProgressCard as Handler,
    settingsPage: SettingsPage,
    openPanel,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  activate() {
    openRefresh();
  },
  deactivate() {
    closeRefresh();
    autoOpened.clear();
  },
});

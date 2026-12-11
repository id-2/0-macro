// Previous release 0.1.0 web module of `rox.shared-notes` (for update/rollback testing).
import {
  type Dispose,
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { NoteCard, ProposalsPanel, SettingsPage } from '../views';
import manifest from './rox-extension.json';

const disposers: Dispose[] = [];

async function reviewProposals(
  host: Host,
  objects: ObjectRef[]
): Promise<void> {
  if (objects[0]) await host.ui.open('proposals-panel', objects[0]);
}

async function openNotes(host: Host): Promise<void> {
  await host.ui.open('proposals-panel');
}

async function onSessionUpdated(
  host: Host,
  event: HostEvent<{ documentId?: string }>
): Promise<void> {
  if (event.payload.documentId) host.log.info('note_sync_v010');
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    proposalsPanel: ProposalsPanel,
    noteCard: NoteCard as Handler,
    reviewProposals,
    openNotes,
    settingsPage: SettingsPage,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  activate(host) {
    disposers.push(host.permissions.onChange(() => {}));
  },
  deactivate() {
    while (disposers.length > 0) disposers.pop()?.();
  },
  async diagnose(host) {
    if (!host.permissions.has('sessions.read')) {
      return [
        {
          code: 'permission_revoked',
          messageKey: 'diag_missing_sessions_read',
        },
      ];
    }
    return [];
  },
});

// Web module of `rox.shared-notes` (0.1.1).
import {
  type Dispose,
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import manifest from './rox-extension.json';
import { NoteCard, ProposalsPanel, SettingsPage } from './views';

const listeners = new Set<(documentId: string) => void>();
const disposers: Dispose[] = [];

export function subscribeNoteRefresh(
  listener: (documentId: string) => void
): Dispose {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function activeListenerCount(): number {
  return listeners.size + disposers.length;
}

async function reviewProposals(
  host: Host,
  objects: ObjectRef[]
): Promise<void> {
  const first = objects[0];
  if (!first) return;
  await host.ui.open('proposals-panel', first);
}

async function openNotes(host: Host): Promise<void> {
  await host.ui.open('proposals-panel');
}

async function onSessionUpdated(
  _host: Host,
  event: HostEvent<{ documentId?: string }>
): Promise<void> {
  const docId = event.payload.documentId;
  if (!docId) return;
  for (const listener of listeners) listener(docId);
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
    disposers.push(
      host.permissions.onChange(() => {
        if (!host.permissions.has('sessions.read')) {
          host.log.warn('missing_sessions_read');
        }
      })
    );
  },
  deactivate() {
    while (disposers.length > 0) {
      disposers.pop()?.();
    }
    listeners.clear();
  },
  async diagnose(host) {
    const problems: { code: string; messageKey: string }[] = [];
    if (!host.permissions.has('sessions.read')) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'diag_missing_sessions_read',
      });
    }
    return problems;
  },
});

import '@app/index.css';
import {
  $readProperties,
  editBlockData,
} from '@app/features/block-md/component/block-data';
import {
  $readMarginNotes,
  noteAnchor,
} from '@app/features/block-md/component/block-notes';
import {
  $readBlockOutline,
  type OutlineBlock,
} from '@app/features/block-md/component/block-outline';
import { ListEditRecovery } from '@app/features/block-md/component/RecoveredListEdits';
import { AnalyticsContextProvider } from '@app/lib/analytics/analytics-context';
import { PosthogProvider } from '@app/lib/analytics/posthog';
import {
  type CollabMarkdownControls,
  CollabMarkdownEditor,
} from '@core/collab-surface/CollabMarkdownEditor';
import { ingestLocalSnapshot } from '@core/collab-surface/createCollabSurface';
import { initializeLexical } from '@core/component/LexicalMarkdown/init';
import { ChannelDirectoryProvider } from '@core/context/channels';
import { EmailLinksContextProvider } from '@core/context/emailLinks';
import { QuickAccessProvider } from '@core/context/quickAccess/QuickAccessProvider';
import { UserContextProvider } from '@core/context/user';
import { useHotKeyRoot } from '@core/hotkey/hotkeys';
import { EntityProvider } from '@entity';
import { staticChannelDirectory } from '@queries/channel/directory';
import { createLoroManager } from '@rox-one/collaboration/collab/manager';
import type { RawUpdate } from '@rox-one/collaboration/collab/shared';
import {
  IDBSnapshotStore,
  LORO_SNAPSHOT_DB_NAME,
} from '@rox-one/collaboration/collab/snapshot-store';
import { SyncSourceStatus } from '@rox-one/collaboration/collab/source';
import {
  BrowserWALStore,
  LORO_WAL_DB_NAME,
} from '@rox-one/collaboration/collab/wal';
import { createSyncSocket } from '@rox-one/collaboration/sync-service/socket';
import {
  mapToSyncStatus,
  SyncServiceSource,
} from '@rox-one/collaboration/sync-service/source';
import { createWebsocketStateSignal } from '@rox-one/collaboration/websocket/solid/state-signal';
import { MARKDOWN_LORO_SCHEMA } from '@rox-one/lexical-core/markdown-loro-schema';
import { Route, Router } from '@solidjs/router';
import { QueryClient, QueryClientProvider } from '@tanstack/solid-query';
import { DragDropProvider } from '@thisbeyond/solid-dnd';
import { $getSelection, $isRangeSelection, type LexicalEditor } from 'lexical';
import { render } from 'solid-js/web';

/** One block as a reader sees it: where it sits, its text and its metadata. */
export type BlockSummary = {
  depth: number;
  text: string;
  fields: Record<string, string>;
  notes: string[];
};

declare global {
  interface Window {
    /** Set by the spec: the sync socket URL with a fresh token. */
    syncUrl: () => Promise<string>;
    documentTest: {
      blocks: () => BlockSummary[];
      /** The document as this replica's Loro state holds it. */
      stored: () => unknown;
      /** The block the editor's selection is in, with its text offsets. */
      selected: () => { block: string; from: number; to: number } | undefined;
      /** What a reload could restore: the snapshot, and edits not yet sent. */
      savedLocally: () => Promise<{ snapshot: boolean; undelivered: number }>;
      setField: (text: string, name: string, value: string) => boolean;
      addNote: (text: string, id: string, body: string) => boolean;
    };
  }
}

const params = new URLSearchParams(location.search);
const documentId = params.get('document') ?? '';
const canEdit = params.get('access') !== 'view';

initializeLexical();

/**
 * The editor, sync source, local stores and recovery notice the app uses, over a
 * socket whose address the spec supplies in place of the storage service.
 */
function createSession() {
  const snapshots = new IDBSnapshotStore<RawUpdate>(
    LORO_SNAPSHOT_DB_NAME,
    documentId
  );
  const log = new BrowserWALStore<RawUpdate>(LORO_WAL_DB_NAME, documentId);
  const loroManager = createLoroManager(MARKDOWN_LORO_SCHEMA, { documentId });
  const socket = createSyncSocket(() => window.syncUrl());
  const state = createWebsocketStateSignal(socket);
  const source = new SyncServiceSource(socket, documentId, {
    status: () => mapToSyncStatus(state()),
  });
  const load = async () => {
    await ingestLocalSnapshot(loroManager, snapshots, log);
    const initial = await source.doInitialSync();
    if (initial.isErr()) throw initial.error;
    await loroManager.ingest({
      kind: 'dss',
      snapshot: initial.value.snapshot,
    });
  };
  load().catch((error) => console.error('document session', error));
  return {
    loroManager,
    syncSource: () => source,
    connectionError: () => undefined,
    savedLocally: async () => ({
      snapshot: (await snapshots.load()) !== null,
      undelivered: (await log.getAll()).filter((entry) => !entry.delivered)
        .length,
    }),
  };
}

function exposeDocument(
  editor: LexicalEditor,
  session: ReturnType<typeof createSession>
) {
  const outline = () =>
    editor.getEditorState().read($readBlockOutline, { editor });
  const find = (text: string): OutlineBlock => {
    const rows = outline().filter((row) => row.text === text);
    if (rows.length !== 1)
      throw new Error(`${rows.length} blocks read ${text}`);
    return rows[0];
  };
  window.documentTest = {
    stored: () => session.loroManager.doc.getMap('root').toJSON(),
    savedLocally: session.savedLocally,
    selected: () =>
      editor.getEditorState().read(
        () => {
          const selection = $getSelection();
          if (!$isRangeSelection(selection)) return;
          return {
            block: selection.anchor.getNode().getTextContent(),
            from: selection.anchor.offset,
            to: selection.focus.offset,
          };
        },
        { editor }
      ),
    blocks: () =>
      editor.getEditorState().read(
        () => {
          const notes = $readMarginNotes();
          return $readBlockOutline().map((row) => ({
            depth: row.depth,
            text: row.text,
            fields: Object.fromEntries(
              ($readProperties(row)?.fields ?? []).map((f) => [f.name, f.value])
            ),
            notes: notes
              .filter((note) => note.row?.key === row.key)
              .map((note) => note.entry.body),
          }));
        },
        { editor }
      ),
    setField: (text, name, value) => {
      const row = find(text);
      const before = editor
        .getEditorState()
        .read(() => $readProperties(row), { editor });
      if (!before) return false;
      return editBlockData(editor, () => canEdit, {
        kind: 'properties',
        row,
        before,
        value: {
          ...before,
          fields: [
            ...before.fields.filter((field) => field.name !== name),
            { name, type: 'text', value },
          ],
        },
      });
    },
    addNote: (text, id, body) => {
      const row = find(text);
      if (!row.id) return false;
      return editBlockData(editor, () => canEdit, {
        kind: 'note',
        change: {
          row,
          value: {
            id,
            block: row.id,
            body,
            anchor: noteAnchor(text, 0, text.length),
          },
        },
      });
    },
  };
}

function DocumentCollaborationFixture() {
  const session = createSession();
  const onControls = (controls: CollabMarkdownControls) =>
    exposeDocument(controls.getLexical(), session);
  return (
    <main class="relative min-h-screen p-6">
      <CollabMarkdownEditor
        sourceId={documentId}
        useBlockBoundary={false}
        session={session}
        canEdit={() => canEdit}
        onControls={onControls}
      />
      <p data-testid="sync-status">
        {SyncSourceStatus[session.syncSource().status()]}
      </p>
      <ListEditRecovery
        manager={session.loroManager}
        canReplay={() => canEdit}
      />
    </main>
  );
}

/** The context the app shell gives an editor. */
function Fixture() {
  useHotKeyRoot();
  return (
    <QueryClientProvider client={new QueryClient()}>
      <AnalyticsContextProvider>
        <PosthogProvider>
          <EntityProvider>
            <UserContextProvider>
              <EmailLinksContextProvider>
                <ChannelDirectoryProvider
                  directory={staticChannelDirectory(() => [])}
                >
                  <QuickAccessProvider>
                    <DragDropProvider>
                      <DocumentCollaborationFixture />
                    </DragDropProvider>
                  </QuickAccessProvider>
                </ChannelDirectoryProvider>
              </EmailLinksContextProvider>
            </UserContextProvider>
          </EntityProvider>
        </PosthogProvider>
      </AnalyticsContextProvider>
    </QueryClientProvider>
  );
}

const root = document.getElementById('root');
if (!root) throw new Error('Missing root');
render(
  () => (
    <Router>
      <Route path="*" component={Fixture} />
    </Router>
  ),
  root
);

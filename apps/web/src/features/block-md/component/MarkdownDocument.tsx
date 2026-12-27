import { t } from '@app/lib/i18n';
import { PageJumpButton } from '@app/components/discussion/page-jump-button';
import { TraceFlow, useFlow } from '@app/observability/flow';
import { useResolvedParam } from '@core/component/ParamsProvider';
import { useIsAuthenticated, useUserId } from '@core/context/user';
import { ScrollArea } from '@core/component/ScrollArea';
import { fireAndForget } from '@core/util/fireAndForget';
import type { DocumentEntity } from '@entity';
import SidebarSimple from '@icon/system/regular/sidebar-simple.svg';
import {
  createLoroManager,
  type LoroManager,
} from '@rox-one/collaboration/collab/manager';
import type { RawUpdate } from '@rox-one/collaboration/collab/shared';
import {
  IDBSnapshotStore,
  LORO_SNAPSHOT_DB_NAME,
} from '@rox-one/collaboration/collab/snapshot-store';
import type {
  InitialSync,
  SyncError,
} from '@rox-one/collaboration/collab/source';
import {
  BrowserWALStore,
  LORO_WAL_DB_NAME,
} from '@rox-one/collaboration/collab/wal';
import { MARKDOWN_LORO_SCHEMA } from '@rox-one/lexical-core/markdown-loro-schema';
import type { Span } from '@rox-one/observability';
import { createElementSize } from '@solid-primitives/resize-observer';
import { Button, Scroll } from '@ui';

import type { ResultAsync } from 'neverthrow';
import {
  batch,
  createEffect,
  createMemo,
  createSignal,
  on,
  type ParentProps,
  Show,
  Suspense,
} from 'solid-js';
import { blockViewName } from '../block-view-link';
import { URL_PARAMS } from '../constants';
import {
  type MarkdownDocumentContextValue,
  MarkdownDocumentProvider,
  useMarkdownDocument,
} from '../context/markdown-document-context';
import {
  createMarkdownDocumentState,
  type MarkdownDocumentState,
} from '../context/markdown-document-state';
import { GuideNavigation } from '../guide/GuideNavigation';
import { GuidePager } from '../guide/GuidePager';
import { useGuideLayout } from '../guide-mode';
import { HistoryProvider, useHistory } from '../history/HistoryContext';
import { HistoryWorkspace } from '../history/HistoryWorkspace';
import { stampLoroSnapshotState } from '../observability';
import type { MarkdownDocumentKind, MarkdownDocumentSource } from '../types';
import { MarginReader } from './BlockNotes';
import { BlockOutline, WorkspaceConnection } from './BlockOutline';
import { MarkdownNameProvider } from './MarkdownNameProvider';
import { MarkdownSkeleton } from './MarkdownSkeleton';
import { Notebook } from './Notebook';
import { ListEditRecovery } from './RecoveredListEdits';

type MarkdownLoroManager = LoroManager<typeof MARKDOWN_LORO_SCHEMA>;
type SnapshotResult = {
  outcome: 'seeded' | 'discarded' | 'unavailable' | 'error';
  bytes?: number;
};

const snapshotStepNames = {
  optimistic: 'doc.snapshot.optimistic',
  local: 'doc.snapshot.local-cache',
  s3: 'doc.snapshot.s3-cache',
  remote: 'doc.snapshot.remote-sync',
} as const;

type SnapshotSource = keyof typeof snapshotStepNames;

async function recordSnapshotResult(
  parentSpan: Span | undefined,
  source: SnapshotSource,
  operation: Promise<SnapshotResult>
): Promise<void> {
  try {
    const { outcome, bytes } = await operation;
    parentSpan?.event('doc.snapshot.result', {
      'snapshot.source': source,
      ...(bytes !== undefined && { 'snapshot.bytes': bytes }),
      outcome,
    });
  } catch {
    parentSpan?.event('doc.snapshot.result', {
      'snapshot.source': source,
      outcome: 'error',
    });
  }
}

function startSnapshotIngest(
  parentSpan: Span | undefined,
  source: SnapshotSource,
  loroManager: MarkdownLoroManager,
  ingest: () => Promise<SnapshotResult>
): void {
  parentSpan?.event('doc.snapshot.attempt', {
    'snapshot.source': source,
  });

  const operation = parentSpan
    ? parentSpan.span(snapshotStepNames[source], async (snapshotSpan) => {
        snapshotSpan.setAttr('snapshot.source', source);
        try {
          const result = await ingest();
          snapshotSpan.setAttr('outcome', result.outcome);
          if (result.bytes !== undefined) {
            snapshotSpan.setAttr('snapshot.bytes', result.bytes);
          }
          if (result.outcome === 'seeded') {
            stampLoroSnapshotState(snapshotSpan, loroManager.doc);
          } else if (result.outcome === 'error') {
            snapshotSpan.error('snapshot ingestion failed');
          }
          return result;
        } catch (error) {
          snapshotSpan.error(error);
          snapshotSpan.setAttr('outcome', 'error');
          throw error;
        }
      })
    : ingest();

  fireAndForget(
    recordSnapshotResult(parentSpan, source, operation),
    'markdown-editor'
  );
}

async function ingestLocalSnapshot(
  loroManager: MarkdownLoroManager,
  snapshotStore: IDBSnapshotStore<RawUpdate>,
  walStore: BrowserWALStore<RawUpdate>
): Promise<SnapshotResult> {
  const localSnapshot = await snapshotStore.load();
  if (!localSnapshot) return { outcome: 'unavailable' };
  const walEntries = await walStore.getAll();
  const seeded = await loroManager.ingest({
    kind: 'local',
    snapshot: localSnapshot,
    walUpdates: walEntries.map((entry) => entry.update),
  });

  if (walEntries.length >= 1) {
    const doc = loroManager.doc;
    const snapshot = doc.export({
      mode: 'shallow-snapshot',
      frontiers: doc.oplogFrontiers(),
    });
    await snapshotStore.save(snapshot);
  }
  return {
    outcome: seeded ? 'seeded' : 'discarded',
    bytes: localSnapshot.length,
  };
}

async function ingestRemoteSnapshot(
  loroManager: MarkdownLoroManager,
  doInitialSync: () => ResultAsync<InitialSync, SyncError>
): Promise<SnapshotResult> {
  const sync = await doInitialSync();
  if (sync.isErr()) {
    console.error('Failed to receive initial sync', sync.error);
    return { outcome: 'error' };
  }
  const bytes = sync.value.snapshot.length;
  const seeded = await loroManager.ingest({
    kind: 'dss',
    snapshot: sync.value.snapshot,
  });
  return { outcome: seeded ? 'seeded' : 'discarded', bytes };
}

async function ingestS3Snapshot(
  loroManager: MarkdownLoroManager,
  loadCachedSnapshot: () => Promise<Uint8Array | undefined>
): Promise<SnapshotResult> {
  const snapshot = await loadCachedSnapshot();
  if (!snapshot) return { outcome: 'unavailable' };
  const seeded = await loroManager.ingest({
    kind: 's3',
    snapshot,
  });
  return {
    outcome: seeded ? 'seeded' : 'discarded',
    bytes: snapshot.length,
  };
}

type MarkdownDocumentProps = {
  documentId: string;
  kind: MarkdownDocumentKind;
  entity?: DocumentEntity;
  state?: MarkdownDocumentState;
  documentSource: MarkdownDocumentSource;
  permissions: {
    canComment: boolean;
    canEdit: boolean;
    isOwner: boolean;
  };
  persistedName: string | undefined;
  fallbackName: string | undefined;
};

export function MarkdownDocument(props: ParentProps<MarkdownDocumentProps>) {
  const [surfaceElement, setSurfaceElement] = createSignal<HTMLElement>();

  const state = props.state ?? createMarkdownDocumentState();

  const context: MarkdownDocumentContextValue = {
    documentId: () => props.documentId,
    kind: () => props.kind,
    documentSource: () => props.documentSource,
    entity: () => props.entity,
    permissions: {
      canComment: () => props.permissions.canComment,
      canEdit: () => props.permissions.canEdit,
      isOwner: () => props.permissions.isOwner,
    },
    persistedName: () => props.persistedName,
    fallbackName: () => props.fallbackName,
    state,
    element: surfaceElement,
  };

  return (
    <MarkdownDocumentProvider context={context}>
      <MarkdownNameProvider>
        <div
          ref={setSurfaceElement}
          class="size-full select-none overscroll-none overflow-hidden flex flex-col relative"
          tabIndex={-1}
        >
          <HistoryProvider documentId={() => props.documentId}>
            <HistoryWorkspace>{props.children}</HistoryWorkspace>
          </HistoryProvider>
        </div>
      </MarkdownNameProvider>
    </MarkdownDocumentProvider>
  );
}

type MarkdownSnapshotIngestOptions = {
  doInitialSync?: () => ResultAsync<InitialSync, SyncError>;
  optimisticSnapshot?: Uint8Array<ArrayBufferLike>;
  loadCachedSnapshot?: () => Promise<Uint8Array | undefined>;
  onDataReady?: () => void;
};

function useMarkdownSnapshotIngest(
  loroManager: MarkdownLoroManager,
  options: MarkdownSnapshotIngestOptions
) {
  const { documentId: getDocumentId } = useMarkdownDocument();
  const documentId = getDocumentId();
  const flow = useFlow();
  const snapshotStore = new IDBSnapshotStore<RawUpdate>(
    LORO_SNAPSHOT_DB_NAME,
    documentId
  );
  const walStore = new BrowserWALStore<RawUpdate>(LORO_WAL_DB_NAME, documentId);

  createEffect(
    on(
      () => options.doInitialSync,
      (doInitialSync) => {
        if (!doInitialSync) return;
        options.onDataReady?.();

        const span = flow.span;
        if (options.optimisticSnapshot) {
          startSnapshotIngest(span, 'optimistic', loroManager, async () => {
            const seeded = await loroManager.ingest({
              kind: 'optimistic',
              snapshot: options.optimisticSnapshot!,
            });
            return {
              outcome: seeded ? 'seeded' : 'discarded',
              bytes: options.optimisticSnapshot!.length,
            };
          });
        }
        startSnapshotIngest(span, 'local', loroManager, () =>
          ingestLocalSnapshot(loroManager, snapshotStore, walStore)
        );
        startSnapshotIngest(span, 's3', loroManager, () =>
          ingestS3Snapshot(
            loroManager,
            options.loadCachedSnapshot ?? (async () => undefined)
          )
        );
        startSnapshotIngest(span, 'remote', loroManager, () =>
          ingestRemoteSnapshot(loroManager, doInitialSync)
        );
      }
    )
  );
}

export type MarkdownDocumentContentProps = MarkdownSnapshotIngestOptions & {
  hotkeyScope?: string;
  autoFocus?: boolean;
  /** The folder this document is read in as a book, if any. */
  bookFolderId?: string;
};

/** Width of the guide layout's contents column (the reference's 248px). */
const GUIDE_NAV_WIDTH = 248;
/**
 * The narrowest pane that docks the contents beside the full 768px reading
 * column and its 24px side padding; narrower panes open the contents over the
 * text from a button so the column keeps its room. Margin notes move beside
 * the text only where the rest of the pane also fits their column.
 */
const GUIDE_DOCK_MIN_WIDTH = GUIDE_NAV_WIDTH + 768 + 48;

export function MarkdownDocumentContent(props: MarkdownDocumentContentProps) {
  const {
    documentId: getDocumentId,
    state,
    kind,
    element,
    permissions,
    documentSource,
  } = useMarkdownDocument();
  const { md, setMd } = state.editor;
  const signedIn = useIsAuthenticated();
  const viewer = useUserId();
  const size = createElementSize(element);
  const wide = () => (size.width ?? 0) >= 960;
  const [expanded, setExpanded] = createSignal(false);
  const [planWidth, setPlanWidth] = createSignal<number>();
  const maxWidth = () => Math.floor((size.width ?? 0) / 2);
  const clampWidth = (value: number) =>
    Math.max(300, Math.min(value, maxWidth()));
  const paneWidth = () => clampWidth(planWidth() ?? 360);
  const canWrite = () =>
    documentSource().type === 'sync' &&
    permissions.canEdit() &&
    signedIn() === true &&
    !!viewer();
  const split = () => !!outline() && wide() && !expanded();
  // The block outline takes the left of the pane while it is open; the guide
  // contents return when it closes.
  const guide = useGuideLayout();
  const guideActive = () => guide() && !outline();
  const guideDocked = () =>
    guideActive() && (size.width ?? 0) >= GUIDE_DOCK_MIN_WIDTH;
  const [guideOverlay, setGuideOverlay] = createSignal(false);
  let guideToggle: HTMLButtonElement | undefined;
  const closeGuideOverlay = (returnFocus: HTMLElement | undefined) => {
    setGuideOverlay(false);
    returnFocus?.focus({ preventScroll: true });
  };
  const outline = createMemo(
    () => {
      if (kind() !== 'document' || !md.outlineOpen) return;
      const { editor, scrollContainer } = md;
      if (editor && scrollContainer)
        return {
          editor,
          scrollContainer,
          viewer: viewer(),
          signedIn: signedIn(),
          editable: permissions.canEdit(),
          source: documentSource().type,
        };
    },
    undefined,
    {
      equals: (prev, next) =>
        prev === next ||
        (prev !== undefined &&
          next !== undefined &&
          prev.editor === next.editor &&
          prev.scrollContainer === next.scrollContainer &&
          prev.viewer === next.viewer &&
          prev.signedIn === next.signedIn &&
          prev.editable === next.editable &&
          prev.source === next.source),
    }
  );
  const documentId = getDocumentId();

  // A link to a saved view opens the plan on it, over the whole pane.
  const linkedView = useResolvedParam(state.params, URL_PARAMS.view);
  createEffect(() => {
    const name = blockViewName(linkedView(), documentId);
    if (!name || kind() !== 'document') return;
    batch(() => {
      setExpanded(true);
      setMd({ requestedView: { name }, outlineOpen: true });
    });
  });

  const loroManager = createLoroManager(MARKDOWN_LORO_SCHEMA, {
    documentId,
    parentSpan: useFlow().span,
  });

  useMarkdownSnapshotIngest(loroManager, props);
  const [scroller, setScroller] = createSignal<HTMLDivElement>();

  return (
    <div class="w-full grow overflow-hidden relative" data-block-content>
<<<<<<< HEAD
      <ListRecoveryForViewer manager={loroManager} />
      <Scroll
        inert={!!outline() && !split()}
        style={
          split()
            ? {
                'margin-left': paneWidth() + 'px',
                width: `calc(100% - ${paneWidth()}px)`,
              }
            : guideDocked()
              ? {
                  'margin-left': GUIDE_NAV_WIDTH + 'px',
                  width: `calc(100% - ${GUIDE_NAV_WIDTH}px)`,
                }
              : {}
        }
        class="relative"
        scrollRef={(element) => {
          state.editor.setMd({
            scrollContainer: element,
          });
        }}
      >
        <div class="relative portal-scope touch:pt-(--mobile-content-inset-top) touch:pb-(--mobile-content-inset-bottom)">
          <MarginReader
            editor={kind() === 'document' ? md.editor : undefined}
            scrollContainer={md.scrollContainer}
            canEdit={kind() === 'document' && canWrite()}
            guide={guideActive()}
          >
            <Suspense fallback={<MarkdownSkeleton />}>
              <TraceFlow name="doc.editor">
                <Notebook
                  loroManager={loroManager}
                  documentId={documentId}
                  hotkeyScope={props.hotkeyScope}
                  autoFocus={props.autoFocus ?? false}
                />
              </TraceFlow>
            </Suspense>
          </MarginReader>
          <Show when={guideActive() && props.bookFolderId}>
            {(folderId) => (
              <GuidePager folderId={folderId()} documentId={documentId} />
            )}
          </Show>
        </div>
      </Scroll>
      <Show when={guideActive()}>
        <Show
          when={guideDocked()}
          fallback={
            <>
              <Button
                ref={(button: HTMLButtonElement) => {
                  guideToggle = button;
                }}
                variant="ghost"
                size="icon-md"
                class="absolute left-2 top-2 z-2"
                aria-label={t('markdownEditor.guideOpenNavigation')}
                tooltip={t('markdownEditor.guideOpenNavigation')}
                aria-expanded={guideOverlay()}
                onClick={() => setGuideOverlay((open) => !open)}
              >
                <SidebarSimple />
              </Button>
              <Show when={guideOverlay()}>
                <aside
                  ref={(aside) =>
                    // Move focus into the contents once they are rendered, or
                    // onto the panel while they load, so Escape works at once.
                    queueMicrotask(() =>
                      (
                        aside.querySelector<HTMLElement>('input, button') ??
                        aside
                      ).focus({ preventScroll: true })
                    )
                  }
                  tabIndex={-1}
                  class="absolute inset-y-0 left-0 z-3 max-w-[85%] border-r border-edge-muted bg-panel shadow-lg"
                  style={{ width: GUIDE_NAV_WIDTH + 'px' }}
                  onKeyDown={(event) => {
                    if (event.key !== 'Escape') return;
                    event.stopPropagation();
                    closeGuideOverlay(guideToggle);
                  }}
                >
                  <GuideNavigation
                    documentId={documentId}
                    folderId={props.bookFolderId ?? ''}
                    editor={md.editor}
                    scrollContainer={md.scrollContainer}
                    onNavigate={() => closeGuideOverlay(element())}
                  />
                </aside>
              </Show>
            </>
          }
        >
          <aside
            class="absolute inset-y-0 left-0 z-1 border-r border-edge-muted"
            style={{ width: GUIDE_NAV_WIDTH + 'px' }}
          >
            <GuideNavigation
              documentId={documentId}
              folderId={props.bookFolderId ?? ''}
              editor={md.editor}
              scrollContainer={md.scrollContainer}
            />
          </aside>
        </Show>
      </Show>
      <Show when={outline()} keyed>
        {(surface) => (
          <div
            class="absolute inset-0 z-1"
            classList={{ 'border-r border-edge-muted': split() }}
            style={{ width: split() ? paneWidth() + 'px' : undefined }}
          >
            <WorkspaceConnection.Provider
              value={() => {
                const source = documentSource();
                return source.type === 'sync'
                  ? source.source.status()
                  : undefined;
              }}
            >
              <BlockOutline
                documentId={documentId}
                split={split()}
                toggleSplit={wide() ? () => setExpanded((v) => !v) : undefined}
                allowLinks={documentSource().type === 'sync'}
                canEdit={canWrite()}
                editor={surface.editor}
                scrollContainer={surface.scrollContainer}
                requestedView={md.requestedView}
                ready={md.locationReady === true}
                onClose={() => {
                  setMd({ outlineOpen: false, requestedView: undefined });
                  element()?.focus({ preventScroll: true });
                }}
              />
            </WorkspaceConnection.Provider>
            <Show when={split()}>
              <div
                role="separator"
                aria-label={t('markdownEditor.planWidth')}
                aria-orientation="vertical"
                aria-valuenow={paneWidth()}
                aria-valuemin={300}
                aria-valuemax={maxWidth()}
                tabIndex={0}
                class="absolute inset-y-0 right-0 z-2 w-2 translate-x-1/2 cursor-col-resize touch-none hover:bg-accent/20 focus-visible:bg-accent/30"
                onPointerDown={(event) => {
                  if (event.button !== 0) return;
                  event.currentTarget.setPointerCapture(event.pointerId);
                  event.preventDefault();
                }}
                onPointerMove={(event) => {
                  if (!event.currentTarget.hasPointerCapture(event.pointerId))
                    return;
                  const parent = event.currentTarget.parentElement;
                  if (parent)
                    setPlanWidth(
                      clampWidth(
                        Math.round(
                          event.clientX - parent.getBoundingClientRect().left
                        )
                      )
                    );
                }}
                onDblClick={() => setPlanWidth(undefined)}
                onKeyDown={(event) => {
                  if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight')
                    return;
                  event.preventDefault();
                  event.stopPropagation();
                  setPlanWidth(
                    clampWidth(
                      paneWidth() + (event.key === 'ArrowLeft' ? -24 : 24)
                    )
                  );
                }}
              />
            </Show>
          </div>
        )}
      </Show>
||||||| 969dd62ca1
      <Scroll
        class="relative"
        scrollRef={(element) => {
          state.editor.setMd({
            scrollContainer: element,
          });
        }}
      >
        <div class="relative portal-scope touch:pt-(--mobile-content-inset-top) touch:pb-(--mobile-content-inset-bottom)">
          <Suspense fallback={<MarkdownSkeleton />}>
            <TraceFlow name="doc.editor">
              <Notebook
                loroManager={loroManager}
                documentId={documentId}
                hotkeyScope={props.hotkeyScope}
                autoFocus={props.autoFocus ?? false}
              />
            </TraceFlow>
          </Suspense>
        </div>
      </Scroll>
=======
      <ScrollArea.Root class="h-full w-full relative">
        <ScrollArea.Viewport
          ref={(element) => {
            setScroller(element);
            state.editor.setMd({
              scrollContainer: element,
            });
          }}
          class="h-full flex-auto"
        >
          <div>
            <div class="relative portal-scope touch:pt-(--mobile-content-inset-top) touch:pb-(--mobile-content-inset-bottom)">
              <Suspense fallback={<MarkdownSkeleton insideScroll />}>
                <TraceFlow name="doc.editor">
                  <Notebook
                    loroManager={loroManager}
                    documentId={documentId}
                    hotkeyScope={props.hotkeyScope}
                    autoFocus={props.autoFocus ?? false}
                  />
                </TraceFlow>
              </Suspense>
            </div>
          </div>
        </ScrollArea.Viewport>
        <ScrollArea.Scrollbar />
      </ScrollArea.Root>
      <PageJumpButton
        scroller={scroller}
        column={() => state.editor.md.contentRef}
      />
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
    </div>
  );
}

function ListRecoveryForViewer(props: { manager: MarkdownLoroManager }) {
  const { kind, documentSource, permissions } = useMarkdownDocument();
  // History keeps the live editor mounted. Only the recovery observer
  // must stop, so its queued replay cannot write behind the preview.
  const history = useHistory();
  const viewer = useUserId();
  const isAuthenticated = useIsAuthenticated();
  return (
    <Show
      when={
        !history.isOpen() &&
        kind() === 'document' &&
        documentSource().type === 'sync' &&
        permissions.canEdit() &&
        isAuthenticated() === true &&
        viewer()
      }
      keyed
    >
      {(activeViewer) => (
        <ListEditRecovery
          manager={props.manager}
          canReplay={() =>
            !history.isOpen() &&
            viewer() === activeViewer &&
            isAuthenticated() === true &&
            permissions.canEdit() === true &&
            documentSource().type === 'sync' &&
            kind() === 'document'
          }
        />
      )}
    </Show>
  );
}

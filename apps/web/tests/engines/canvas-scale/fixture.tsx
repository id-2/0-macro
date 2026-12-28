import '../../../src/index.css';
import { applyTheme } from '@app/features/theme/utils/themeUtils';
import { AnalyticsContextProvider } from '@app/lib/analytics/analytics-context';
import { PosthogProvider } from '@app/lib/analytics/posthog';
import { ToastRegion } from '@core/component/Toast/ToastRegion';
import { ChannelDirectoryProvider } from '@core/context/channels';
import { QuickAccessContextProvider } from '@core/context/quickAccess/context';
import type {
  QuickAccessContextValue,
  QuickAccessList,
} from '@core/context/quickAccess/types';
import { UserContextProvider } from '@core/context/user';
import { attachGlobalDOMScope, useHotKeyRoot } from '@core/hotkey/hotkeys';
import { staticChannelDirectory } from '@queries/channel/directory';
import { queryClient } from '@queries/client';
import type { GraphicsDocument, GraphicsEditor } from '@rox-one/graphics';
import { paintOrder } from '@rox-one/graphics';
import { QueryClientProvider } from '@tanstack/solid-query';
import { DragDropProvider } from '@thisbeyond/solid-dnd';
import { LoroDoc } from 'loro-crdt';
import { createSignal, type JSX, Show } from 'solid-js';
import { render } from 'solid-js/web';
import { CanvasNextEditor } from '../../../src/features/block-canvas/canvas-next';
import { readSharedCanvas } from '../../../src/features/block-canvas/core/collaboration';
import { importCanvasMarkdown } from '../../../src/features/block-canvas/primitives/text-lexical';
import {
  type CanvasSession,
  createCanvasSession,
} from '../../../src/features/block-canvas/queries/canvas-session';
import { MemorySyncServer } from '../../../src/features/block-fig/browser-test/memory-sync';
import {
  createLargeScene,
  type LargeSceneCounts,
  NODE_MARKDOWN,
  nodeId,
} from './scene';

/** A document as plain values, for comparing what was saved with what opens. */
export type CanvasRecord = {
  /** Every item but its sort key, which each projection makes anew. */
  items: Record<string, string>;
  /** Ids from the bottom to the top. */
  order: readonly string[];
};

export type CanvasScaleFixture = {
  counts: LargeSceneCounts;
  nodeId: (index: number) => string;
  /** The editor of the canvas on screen, once it has mounted. */
  editor?: GraphicsEditor;
  /** Milliseconds from starting to open the canvas until all of it is painted. */
  opened?: number;
  /** Close the canvas and open it again: from this browser, or a new one. */
  reopen: (from: 'browser' | 'server') => void;
  /** Resolves once every change is stored here and has reached the server. */
  save: () => Promise<boolean>;
  onScreen: () => CanvasRecord;
  onServer: () => CanvasRecord;
};

declare global {
  interface Window {
    canvasScale: CanvasScaleFixture;
  }
}

const DEFAULT_NODES = 3000;
const params = new URLSearchParams(location.search);
const { document: scene, counts } = createLargeScene(
  Number(params.get('nodes') ?? DEFAULT_NODES),
  {
    box: importCanvasMarkdown(NODE_MARKDOWN.box),
    ellipse: importCanvasMarkdown(NODE_MARKDOWN.ellipse),
    markdown: importCanvasMarkdown(NODE_MARKDOWN.markdown),
    mermaid: importCanvasMarkdown(NODE_MARKDOWN.mermaid),
  }
);
const initial = { version: 2, document: scene } as const;
const server = new MemorySyncServer();

function record(document: GraphicsDocument): CanvasRecord {
  return {
    items: Object.fromEntries(
      Object.values(document.items).map((item) => [
        item.id,
        JSON.stringify(
          item.type === 'surface'
            ? item
            : { ...item, placement: { parentId: item.placement.parentId } },
          // Loro returns a map's keys in its own order.
          (_key, value: unknown) =>
            value && typeof value === 'object' && !Array.isArray(value)
              ? Object.fromEntries(
                  Object.entries(value).sort(([a], [b]) => (a < b ? -1 : 1))
                )
              : value
        ),
      ])
    ),
    order: paintOrder(document),
  };
}

// A browser that has not opened the canvas has nothing of it stored.
const run = crypto.randomUUID();
let browser = 0;
let openingAt = 0;
let session: CanvasSession | undefined;
const [opening, setOpening] = createSignal(0);

function open() {
  window.canvasScale.editor = undefined;
  window.canvasScale.opened = undefined;
  openingAt = performance.now();
  setOpening((value) => value + 1);
}

/** Note when the whole canvas has been painted: two frames after it mounted,
 * and once a surface that draws in parts has drawn the last. */
function noteOpened() {
  requestAnimationFrame(() =>
    requestAnimationFrame(() => {
      if (document.querySelector('[data-graphics-pending]')) {
        noteOpened();
        return;
      }
      window.canvasScale.opened = performance.now() - openingAt;
    })
  );
}

window.canvasScale = {
  counts,
  nodeId,
  reopen: (from) => {
    if (from === 'server') browser++;
    open();
  },
  save: () => session?.flush() ?? Promise.resolve(false),
  onScreen: () => record(window.canvasScale.editor!.document),
  onServer: () => {
    const doc = new LoroDoc();
    try {
      doc.import(server.doc.export({ mode: 'snapshot' }));
      return record(readSharedCanvas(doc).document);
    } finally {
      doc.free();
    }
  },
};

function Canvas() {
  const current = createCanvasSession({
    documentId: `canvas-scale-${run}-${browser}`,
    initial,
    userId: 'person',
    canEdit: () => true,
    exists: () => server.exists(),
    initialize: (snapshot) => server.initialize(snapshot),
    connect: () => server.connect('canvas-scale'),
  });
  session = current;
  const doc = () => {
    const state = current.state();
    return state.t === 'ready' ? state.doc : undefined;
  };
  return (
    <Show when={doc()} keyed>
      {(doc) => (
        <CanvasNextEditor
          documentId="canvas-scale"
          initial={initial}
          doc={doc}
          session={current}
          canEdit
          decks={false}
          onReady={(editor, finishText) => {
            current.finishEditing(finishText);
            window.canvasScale.editor = editor;
            noteOpened();
          }}
        />
      )}
    </Show>
  );
}

const noEntities: QuickAccessList<never> = {
  items: () => [],
  totalCount: () => 0,
  hasMore: () => false,
  isLoading: () => false,
  isLoadingMore: () => false,
  error: () => undefined,
  loadMore: async () => {},
};
/** The text editor's mention menu asks for entities; the board has none. */
const quickAccess: QuickAccessContextValue = {
  useList: () => noEntities,
  usesRecordSelection: () => false,
  usesSearchProjection: () => false,
  isLoading: () => false,
  refresh: () => {},
  getById: () => undefined,
  interactionForUser: () => undefined,
};

/** The app's hotkey engine, which the canvas's keys go through. */
function HotkeyRoot(props: { children: JSX.Element }) {
  useHotKeyRoot();
  return (
    <div
      ref={(element) => attachGlobalDOMScope(element)}
      style={{ width: '100vw', height: '100vh' }}
    >
      {props.children}
    </div>
  );
}

applyTheme('Macro Light');
render(
  () => (
    <HotkeyRoot>
      <AnalyticsContextProvider>
        <PosthogProvider>
          <QueryClientProvider client={queryClient}>
            <UserContextProvider>
              <ChannelDirectoryProvider
                directory={staticChannelDirectory(() => [])}
              >
                <QuickAccessContextProvider value={quickAccess}>
                  <DragDropProvider>
                    <Show when={opening()} keyed>
                      {(_attempt) => <Canvas />}
                    </Show>
                    <ToastRegion />
                  </DragDropProvider>
                </QuickAccessContextProvider>
              </ChannelDirectoryProvider>
            </UserContextProvider>
          </QueryClientProvider>
        </PosthogProvider>
      </AnalyticsContextProvider>
    </HotkeyRoot>
  ),
  document.getElementById('app')!
);
open();

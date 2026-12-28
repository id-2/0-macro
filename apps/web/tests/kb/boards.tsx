import type { KbDocument } from '@app/features/kb/context/KbContext';
import { AnalyticsContextProvider } from '@app/lib/analytics/analytics-context';
import { PosthogProvider } from '@app/lib/analytics/posthog';
import { CanvasNextEditor } from '@block-canvas/canvas-next';
import { createCanvasSeed } from '@block-canvas/core/collaboration';
import { sendCardToBoard } from '@block-canvas/primitives/pending-cards';
import { fireAndForget } from '@core/util/fireAndForget';
import { invalidatePreview } from '@queries/preview';
import { createScene, translation } from '@rox-one/graphics';
import { DragDropProvider } from '@thisbeyond/solid-dnd';
import { LoroDoc } from 'loro-crdt';
import { createSignal, For, Show } from 'solid-js';
import { QUOTE_CARD_ID } from './fake-kb-api';

const BOARD_IDS = ['board-1', 'board-2', 'board-3'];

/** Drawn far from the origin, where the camera is before the view fits it. */
const farScene = () =>
  createScene([
    {
      id: 'far',
      type: 'rectangle',
      placement: { parentId: 'scene-root', sortKey: 'a0' },
      transform: translation(6000, 4000),
      geometry: { width: 1200, height: 400 },
      appearance: { fill: 'transparent', stroke: 'black' },
    },
  ]);

const BOARDS = BOARD_IDS.map((id) => {
  const document = id === 'board-2' ? farScene() : createScene([]);
  const initial = { version: 2 as const, document };
  const doc = new LoroDoc();
  doc.import(createCanvasSeed(initial, id));
  return { id, initial, doc };
});

/** The board the library's card goes to next, chosen without the app's search. */
const [target, setTarget] = createSignal<string>();
const [open, setOpen] = createSignal<readonly string[]>([]);

export function addToTargetBoard(document: KbDocument) {
  const board = target();
  if (!board) return;
  sendCardToBoard(board, document, () =>
    window.document.body.setAttribute('data-card-expired', board)
  );
  setOpen((ids) => (ids.includes(board) ? ids : [...ids, board]));
}

/** Three real board editors, each opened by the first card sent to it. */
export function BoardsFixture() {
  return (
    <AnalyticsContextProvider>
      <PosthogProvider>
        <DragDropProvider>
          <div class="flex h-full min-w-0 flex-1 flex-col border-l border-edge-muted">
            <div class="flex gap-2 p-2 text-xs">
              <For each={BOARD_IDS}>
                {(id) => (
                  <button
                    type="button"
                    aria-pressed={target() === id}
                    onClick={() => setTarget(id)}
                  >
                    Use {id}
                  </button>
                )}
              </For>
              <button
                type="button"
                onClick={() =>
                  fireAndForget(invalidatePreview(QUOTE_CARD_ID), 'kb')
                }
              >
                Refresh document
              </button>
            </div>
            <For each={BOARDS}>
              {(board) => (
                <div class="min-h-0 flex-1" data-testid={board.id}>
                  <Show when={open().includes(board.id)}>
                    <CanvasNextEditor
                      documentId={board.id}
                      initial={board.initial}
                      doc={board.doc}
                      canEdit
                      decks={false}
                    />
                  </Show>
                </div>
              )}
            </For>
          </div>
        </DragDropProvider>
      </PosthogProvider>
    </AnalyticsContextProvider>
  );
}

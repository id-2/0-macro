import type { Point } from '@rox-one/graphics';
import { Telemetry } from '@rox-one/observability';
import { createElementSize } from '@solid-primitives/resize-observer';
import { type Accessor, createEffect, onCleanup } from 'solid-js';
import { freeCardPoint } from '../core/card-placement';
import type { CanvasAssetState } from './create-asset-state';
import { DOCUMENT_CARD_SIZE } from './create-asset-state';
import type { CanvasState } from './create-canvas-state';
import { hasPendingCards, takePendingCards } from './pending-cards';

/** Puts the cards sent to this board in the middle of its open view. */
export function createCardReceiver(options: {
  boardId: string;
  state: CanvasState;
  assets: Pick<CanvasAssetState, 'document'>;
  viewport: Accessor<HTMLElement | undefined>;
  center: () => Point;
  /** Leave the slides for the board, where cards go. */
  showBoard: () => void;
}) {
  const size = createElementSize(options.viewport);
  createEffect(() => {
    if (!hasPendingCards(options.boardId)) return;
    options.showBoard();
    if (!size.width || !size.height) return;
    // The view fits its content when it first gets a size; wait that out so
    // the middle is the one the person sees.
    const frame = requestAnimationFrame(() => {
      for (const asset of takePendingCards(options.boardId)) {
        const span = Telemetry.span('canvas.receive_card');
        span.setAttr('canvas.id', options.boardId);
        span.setAttr('document.id', asset.id);
        options.assets.document(
          asset,
          freeCardPoint(
            options.state.editor.document,
            options.center(),
            DOCUMENT_CARD_SIZE
          )
        );
        span.end();
      }
    });
    onCleanup(() => cancelAnimationFrame(frame));
  });
}

import type { Point } from '@rox-one/graphics';
import { createElementSize } from '@solid-primitives/resize-observer';
import { type Accessor, createEffect, on, onCleanup } from 'solid-js';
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
  const place = () => {
    for (const asset of takePendingCards(options.boardId, 'placed'))
      options.assets.document(
        asset,
        freeCardPoint(
          options.state.editor.document,
          options.center(),
          DOCUMENT_CARD_SIZE
        )
      );
  };
  createEffect(
    on(
      [
        () => hasPendingCards(options.boardId),
        () => Boolean(size.width && size.height),
      ],
      ([waiting, sized]) => {
        if (!waiting) return;
        options.showBoard();
        if (!sized) return;
        // The view fits its content from a ResizeObserver, which runs after a
        // frame's callbacks. The second frame is the first one sure to see the
        // middle the person sees.
        let frame = requestAnimationFrame(() => {
          frame = requestAnimationFrame(place);
        });
        onCleanup(() => cancelAnimationFrame(frame));
      }
    )
  );
}

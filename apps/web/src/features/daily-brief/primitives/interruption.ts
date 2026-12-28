import { makeEventListener } from '@solid-primitives/event-listener';

/** How long after a key press the person still counts as typing. */
const TYPING_MS = 20_000;

/** What a window must not cover; a brief on the page needs no window. */
const OCCUPIED =
  '[role="dialog"], [role="alertdialog"], [role="menu"], [data-daily-brief]';

const isShown = (element: Element) => element.getClientRects().length > 0;

export const isTabVisible = (): boolean =>
  document.visibilityState === 'visible';

/**
 * Whether a window may open over what the person is doing: they look at the
 * tab, are not in a call or in the middle of typing, and nothing else is open.
 */
export function createInterruptionCheck(
  isInCall: () => boolean
): (now: Date) => boolean {
  let typedAt = 0;
  makeEventListener(
    window,
    'keydown',
    () => {
      typedAt = Date.now();
    },
    { capture: true, passive: true }
  );
  return (now) =>
    isTabVisible() &&
    !isInCall() &&
    now.getTime() - typedAt > TYPING_MS &&
    ![...document.querySelectorAll(OCCUPIED)].some(isShown);
}

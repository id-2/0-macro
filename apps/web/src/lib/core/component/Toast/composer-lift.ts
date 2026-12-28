import { isMobile } from '@core/mobile/isMobile';
import { debounce, throttle } from '@core/util/debounce';
import {
  type Accessor,
  createEffect,
  createSignal,
  onCleanup,
  untrack,
} from 'solid-js';

type Box = { top: number; bottom: number; left: number; right: number };

/** Space kept between the notices and the composer they stand on. */
const GAP_PX = 12;
/** Pages change in bursts; one look per burst is enough. */
const SETTLE_MS = 120;
/** Set on a composer, or a menu over one, that corner notices must not cover. */
const HOLDER_SELECTOR = '[data-holds-prompts]';

/**
 * How far to raise the corner notices so they cover none of `holders`, given
 * where they rest without a lift. Raising past one holder can reach the next,
 * such as a menu open over its composer. 0 when nothing is in the way, or
 * when no room is left above: notices off the screen help nobody.
 */
export function composerLift(stack: Box, holders: readonly Box[]): number {
  let lift = 0;
  for (const holder of [...holders].sort((a, b) => b.bottom - a.bottom)) {
    const besideStack =
      holder.right <= stack.left || holder.left >= stack.right;
    const clear =
      holder.top >= stack.bottom - lift || holder.bottom <= stack.top - lift;
    if (besideStack || clear) continue;
    lift = Math.ceil(stack.bottom - holder.top + GAP_PX);
  }
  return stack.top - lift < 0 ? 0 : lift;
}

/** A tab left behind keeps its composer's box, but hides it. */
function isShown(holder: HTMLElement): boolean {
  const { width, height } = holder.getBoundingClientRect();
  return (
    width > 0 && height > 0 && getComputedStyle(holder).visibility !== 'hidden'
  );
}

/**
 * The lift for the desktop notice stack, kept current while it shows
 * something. Phones stack notices above their dock instead.
 */
export function createComposerLift(
  stack: Accessor<HTMLElement | undefined>,
  height: Accessor<number>
): Accessor<number> {
  const [lift, setLift] = createSignal(0);
  createEffect(() => {
    const element = stack();
    if (!element || height() === 0 || isMobile()) {
      setLift(0);
      return;
    }
    const measure = () => {
      const { top, bottom, left, right } = element.getBoundingClientRect();
      const raised = untrack(lift);
      const holders = [
        ...document.querySelectorAll<HTMLElement>(HOLDER_SELECTOR),
      ].filter(isShown);
      follow(holders);
      setLift(
        composerLift(
          { top: top + raised, bottom: bottom + raised, left, right },
          holders.map((holder) => holder.getBoundingClientRect())
        )
      );
    };
    const schedule = throttle(measure, SETTLE_MS);
    const settle = debounce(measure, SETTLE_MS);
    // A composer grows as it is typed in, and moves when a pane around it is
    // resized, so its ancestors are watched too.
    const sizes = new ResizeObserver(schedule);
    let followed = new Set<Element>();
    const follow = (holders: readonly HTMLElement[]) => {
      const next = new Set<Element>();
      for (const holder of holders)
        for (
          let element: Element | null = holder;
          element && !next.has(element);
          element = element.parentElement
        )
          next.add(element);
      for (const element of followed)
        if (!next.has(element)) sizes.unobserve(element);
      // Observing an element again would report it again, without end.
      for (const element of next)
        if (!followed.has(element)) sizes.observe(element);
      followed = next;
    };
    schedule();
    // Composers come and go with their pages, and a tab left behind stays in
    // the document as an inert layer.
    const changes = new MutationObserver(schedule);
    changes.observe(document.body, {
      attributeFilter: ['inert'],
      childList: true,
      subtree: true,
    });
    window.addEventListener('resize', schedule);
    // A reply's buttons move with the thread they end.
    window.addEventListener('scroll', settle, { capture: true, passive: true });
    onCleanup(() => {
      schedule.clear();
      settle.clear();
      sizes.disconnect();
      changes.disconnect();
      window.removeEventListener('resize', schedule);
      window.removeEventListener('scroll', settle, { capture: true });
    });
  });
  return lift;
}

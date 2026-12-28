import { Key } from '@solid-primitives/keyed';
import {
  type Accessor,
  createEffect,
  createMemo,
  createSignal,
  type JSX,
  on,
  onCleanup,
  Show,
} from 'solid-js';
import { Dynamic } from 'solid-js/web';
import type { BlockViewRow } from './block-views';

/** The most rows added at once while scrolling. */
const MAX_STEP = 120;

/**
 * How near the screen the end has to be. An end anywhere above counts too: a short
 * column beside a long one is scrolled past, and would otherwise stay empty.
 */
const NEAR = '1000000px 150px 150px 150px';

/**
 * Rows that start with about a screenful and grow as their end nears the screen,
 * so a view of a long document opens at once. Scrolling never removes a row, which
 * keeps focus, open dialogs, drags and the scroll position as they are.
 */
export function GrowingRows(props: {
  rows: readonly BlockViewRow[];
  /** How many rows to draw at first: about a screenful. */
  first: number;
  /** The element that scrolls the view. */
  scroller: HTMLElement | undefined;
  /** The element that marks the end; `li` inside a list. */
  end?: 'div' | 'li';
  children: (
    row: Accessor<BlockViewRow>,
    index: Accessor<number>
  ) => JSX.Element;
}) {
  const [asked, setAsked] = createSignal(props.first);
  const [end, setEnd] = createSignal<HTMLElement>();
  const drawn = createMemo<{ rows: readonly BlockViewRow[]; count: number }>(
    (before) => {
      const rows = props.rows;
      let count = Math.max(before.count, asked());
      // Blocks added above push the last drawn row down; it stays drawn, unless
      // it moves so far that drawing up to it would be slow.
      if (rows !== before.rows) {
        const last =
          before.rows[Math.min(before.count, before.rows.length) - 1]?.key;
        const moved = rows.findIndex((row) => row.key === last);
        if (moved >= count && moved < count + MAX_STEP) count = moved + 1;
      }
      return { rows, count };
    },
    { rows: [], count: props.first }
  );
  const more = () => drawn().count < drawn().rows.length;
  // Made anew after each step, because an observer reports only a change and the
  // end can still be near the screen.
  createEffect(
    on(
      [drawn, end, () => props.scroller],
      ([{ rows, count }, marker, root]) => {
        if (!marker || !root || count >= rows.length) return;
        if (typeof IntersectionObserver === 'undefined') {
          setAsked(rows.length);
          return;
        }
        const observer = new IntersectionObserver(
          (entries) => {
            if (entries.some((entry) => entry.isIntersecting))
              setAsked(count + Math.min(MAX_STEP, Math.max(count, 20)));
          },
          { root, rootMargin: NEAR }
        );
        observer.observe(marker);
        onCleanup(() => observer.disconnect());
      }
    )
  );
  return (
    <>
      <Key each={drawn().rows.slice(0, drawn().count)} by="key">
        {(row, index) => props.children(row, index)}
      </Key>
      <Show when={more()}>
        <Dynamic
          component={props.end ?? 'div'}
          ref={setEnd}
          aria-hidden="true"
          class="h-px shrink-0"
        />
      </Show>
    </>
  );
}

import { ScrollArea } from '@core/component/ScrollArea';
import { type JSX, Show } from 'solid-js';

/** A block view's scroll surface: fills its parent and scrolls what overflows. */
export function BlockScroll(props: {
  children: JSX.Element;
  scrollRef?: (element: HTMLDivElement) => void;
  /** Scroll sideways too. Vertical only when absent. */
  orientation?: 'both';
  /** Show the horizontal scrollbar as well as the vertical one. */
  scrollbars?: 'both';
}) {
  return (
    <ScrollArea.Root class="size-full">
      <ScrollArea.Viewport
        ref={(element) => props.scrollRef?.(element)}
        class={
          props.orientation === 'both' ? 'overflow-x-auto' : 'overflow-x-hidden'
        }
      >
        {props.children}
      </ScrollArea.Viewport>
      <ScrollArea.Scrollbar />
      <Show when={props.scrollbars === 'both'}>
        <ScrollArea.Scrollbar horizontal />
      </Show>
    </ScrollArea.Root>
  );
}

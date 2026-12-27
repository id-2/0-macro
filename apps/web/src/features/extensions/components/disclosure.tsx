import CaretRightIcon from '@icon/system/regular/caret-right.svg';
import type { ParentProps } from 'solid-js';

/** Exact values behind a plain label: closed at first, one press away. */
export function Disclosure(props: ParentProps<{ summary: string }>) {
  return (
    <details class="group">
      <summary class="-mx-2 flex min-h-8 w-fit list-none items-center gap-1.5 rounded-lg px-2 text-xs font-medium text-ink-muted outline-none hover:bg-hover hover:text-ink keyboard:focus-visible:ring-2 keyboard:focus-visible:ring-edge-focus touch:min-h-11 [&::-webkit-details-marker]:hidden">
        <CaretRightIcon class="size-3 shrink-0 transition-transform duration-120 group-open:rotate-90 motion-reduce:transition-none" />
        {props.summary}
      </summary>
      <div class="pt-1 pb-2">{props.children}</div>
    </details>
  );
}

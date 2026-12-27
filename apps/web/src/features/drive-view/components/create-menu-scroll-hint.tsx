import { onElementConnect } from '@core/util/onElementConnect';
import CaretDownIcon from '@icon/system/regular/caret-down.svg';
import { createSignal, onCleanup, type ParentProps, Show } from 'solid-js';

/**
 * The choices of a create menu that may be taller than its box. While more of
 * them wait below, the bottom edge fades out under an arrow; the menu itself
 * scrolls.
 */
export function CreateMenuChoices(props: ParentProps) {
  const [hasMore, setHasMore] = createSignal(false);
  const observer = new IntersectionObserver(([entry]) => {
    if (entry) setHasMore(!entry.isIntersecting);
  });
  onCleanup(() => observer.disconnect());

  return (
    <>
      <div class="flex flex-col divide-y divide-edge-divider border-none">
        {props.children}
        <div
          ref={(end) => onElementConnect(end, () => observer.observe(end))}
          class="-mt-1.5 h-1.5"
          aria-hidden="true"
        />
      </div>
      <Show when={hasMore()}>
        <div
          class="pointer-events-none sticky bottom-0 -mt-10 flex h-10 shrink-0 items-end justify-center bg-linear-to-t from-menu to-transparent pb-1.5 text-ink-muted"
          data-testid="create-menu-more"
          aria-hidden="true"
        >
          <CaretDownIcon class="size-4" />
        </div>
      </Show>
    </>
  );
}

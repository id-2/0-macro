import { HoverCard } from '@core/component/HoverCard';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { Popover } from '@kobalte/core/popover';
import { cn } from '@ui';
import { type JSX, Show } from 'solid-js';

const CONTENT_CLASS =
  'menu-surface max-w-[min(20rem,calc(100vw-2rem))] rounded-xl p-3 text-xs leading-relaxed text-ink whitespace-normal wrap-break-word outline-none';
const TRIGGER_CLASS =
  'rounded-lg outline-none focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-edge-focus';

/**
 * A button that explains itself: its card opens on hover and on keyboard
 * focus, and by a tap on touch screens. `label` is what a screen reader hears,
 * so it carries the value and the explanation without the card.
 */
export function HomeHint(props: {
  label: string;
  content: JSX.Element;
  class?: string;
  children: JSX.Element;
}) {
  return (
    <Show
      when={!isTouchDevice()}
      fallback={
        <Popover modal={false} gutter={6}>
          <Popover.Trigger
            type="button"
            aria-label={props.label}
            class={cn(TRIGGER_CLASS, props.class)}
          >
            {props.children}
          </Popover.Trigger>
          <Popover.Portal>
            <Popover.Content class={cn(CONTENT_CLASS, 'z-action-menu')}>
              {props.content}
            </Popover.Content>
          </Popover.Portal>
        </Popover>
      }
    >
      <HoverCard
        trigger={props.children}
        triggerAs="button"
        triggerAriaLabel={props.label}
        triggerClass={cn(TRIGGER_CLASS, props.class)}
        content={<div class={CONTENT_CLASS}>{props.content}</div>}
        placement="bottom-start"
        openDelay={250}
        closeDelay={200}
        gutter={6}
        overflowPadding={16}
        flip
        fitViewport
        keepOpenOnTriggerPress
        keyboard
      />
    </Show>
  );
}

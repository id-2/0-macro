import { children, type JSX, Show } from 'solid-js';

/** The row's code link, when it has one. */
export function ConversationRowTrailing(props: { children?: JSX.Element }) {
  const content = children(() => props.children);
  return (
    <Show when={content.toArray().length}>
      <span class="conversation-code pointer-events-auto relative flex size-4 shrink-0 items-center justify-center">
        {content()}
      </span>
    </Show>
  );
}

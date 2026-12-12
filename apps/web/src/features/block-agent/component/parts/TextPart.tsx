/** Prose from the user or the agent, rendered as static markdown. */

import { StaticMarkdown } from '@core/component/LexicalMarkdown/component/core/StaticMarkdown';
import { channelTheme } from '@core/component/LexicalMarkdown/theme';
import { createMemo, onCleanup, onMount } from 'solid-js';
import {
  hideIncompleteRoxXml,
  stripLeakedReasoningTags,
} from './hideIncompleteRoxXml';

export function TextPart(props: {
  text: string;
  inFlight?: boolean;
  /** Agent prose stays truncated after a stop, interruption, or reload. */
  hideIncompleteXml?: boolean;
  /**
   * Set what the prose mentions (documents, sessions, pull requests,
   * contacts) in the accent color, as people mentions already are, so an
   * agent's references stand out from its text.
   */
  accentMentions?: boolean;
  observeRender?: (element: HTMLElement) => (() => void) | undefined;
}) {
  // Memoized so an `inFlight` flip that leaves the text unchanged does not
  // rebuild the markdown DOM and reload its images.
  const markdown = createMemo(() => {
    const cleaned = props.hideIncompleteXml
      ? stripLeakedReasoningTags(props.text, {
          inFlight: Boolean(props.inFlight),
        })
      : props.text;
    return props.inFlight || props.hideIncompleteXml
      ? hideIncompleteRoxXml(cleaned)
      : cleaned;
  });
  let content!: HTMLDivElement;
  onMount(() => {
    const stop = props.observeRender?.(content);
    if (stop) onCleanup(stop);
  });

  return (
    // `chat-markdown-container` is the overflow host for KaTeX display math
    // (see index.css).
    <div
      ref={content}
      class="chat-markdown-container whitespace-pre-wrap wrap-break-word max-w-full text-base"
      classList={{ '[&_[data-mention]]:text-accent': props.accentMentions }}
    >
      <StaticMarkdown
        // A streamed reply re-renders only its growing end.
        sections
        markdown={markdown()}
        theme={channelTheme}
        target="internal"
        // Keep resolved mentions visible across stream reparses and completion.
        lazy={false}
      />
    </div>
  );
}

import { ViewShell } from '@app/components/view-shell';
import type { JSX } from 'solid-js';

/** A messenger page's name on touch, where the top bar is hidden. */
export function ExternalPageHeader(props: {
  title: string;
  /** Back to the chat list. */
  leading?: JSX.Element;
}) {
  return (
    <ViewShell.Header class="pb-2">
      <div class="flex items-center gap-1">
        {props.leading}
        <h1 class="text-lg font-semibold text-ink">{props.title}</h1>
      </div>
    </ViewShell.Header>
  );
}

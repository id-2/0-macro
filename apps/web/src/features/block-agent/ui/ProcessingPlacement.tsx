/**
 * Where the session's conversation is processed, above the composer: who runs
 * it, which models read it, where its history is kept, and which providers
 * receive it — as the runtime reports it on its `processing` option. The
 * control pins the session to its selected model, or lets helper models back.
 */

import { Show } from 'solid-js';

export interface ProcessingPlacementProps {
  /** The runtime's description of the current placement. */
  description: string;
  pinned: boolean;
  /** Whether the runtime offers the other processing choice. */
  canToggle: boolean;
  /** A change waits for the runtime to confirm it. */
  changing: boolean;
  disabled: boolean;
  onToggle: () => void;
}

export function ProcessingPlacement(props: ProcessingPlacementProps) {
  return (
    <div
      class="flex items-start gap-2 pb-2 text-xs text-ink-extra-muted"
      data-testid="processing-placement"
    >
      <span class="min-w-0 flex-1">{props.description}</span>
      <Show when={props.canToggle}>
        <button
          type="button"
          class="shrink-0 text-ink-muted underline-offset-2 hover:underline disabled:opacity-50"
          disabled={props.disabled || props.changing}
          onClick={() => props.onToggle()}
        >
          {props.pinned ? 'Allow helper models' : 'Pin to selected model'}
        </button>
      </Show>
    </div>
  );
}

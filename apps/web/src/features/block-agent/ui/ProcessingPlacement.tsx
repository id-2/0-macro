/**
 * Where the session's conversation is processed, above the composer: whether
 * helper models read it, which providers receive it, and where its history is
 * kept. The control pins the session to its selected model, or lets helper
 * models back. The runtime's own account, which names every model by its
 * route, opens under it.
 */

import { t } from '@app/lib/i18n';
import { createSignal, createUniqueId, Show } from 'solid-js';
import { placementRecipients } from '../state/processing-placement';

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
  const [open, setOpen] = createSignal(false);
  const detailsId = createUniqueId();
  const recipients = () => placementRecipients(props.description);
  return (
    <div
      class="flex flex-wrap items-start gap-x-3 gap-y-1 pb-2 text-xs text-ink-extra-muted"
      data-testid="processing-placement"
    >
      <span class="min-w-0 flex-1 basis-60">
        {/* Another runtime's account is not ours to reword. */}
        <Show when={recipients()} fallback={props.description}>
          {(names) => (
            <>
              {props.pinned
                ? t('agentSession.placementPinned', { providers: names() })
                : t('agentSession.placementHelpers', { providers: names() })}
            </>
          )}
        </Show>
      </span>
      <Show when={recipients()}>
        <button
          type="button"
          class="shrink-0 text-ink-muted underline-offset-2 hover:underline"
          aria-expanded={open()}
          aria-controls={detailsId}
          onClick={() => setOpen(!open())}
        >
          {t('agentSession.placementDetails')}
        </button>
      </Show>
      <Show when={props.canToggle}>
        <button
          type="button"
          class="shrink-0 text-ink-muted underline-offset-2 hover:underline disabled:opacity-50"
          disabled={props.disabled || props.changing}
          onClick={() => props.onToggle()}
        >
          {props.pinned
            ? t('agentSession.allowHelpers')
            : t('agentSession.pinModel')}
        </button>
      </Show>
      <Show when={recipients() && open()}>
        <p id={detailsId} class="basis-full [overflow-wrap:anywhere]">
          {props.description}
        </p>
      </Show>
    </div>
  );
}

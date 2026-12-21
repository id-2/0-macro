import { t } from '@app/lib/i18n';
import PuzzlePieceIcon from '@icon/system/regular/puzzle-piece.svg';
import { Button, Spinner } from '@ui';
import { createUniqueId, Show } from 'solid-js';
import type { ExtensionCardModel } from '../core/card-model';
import { actionLabel, actionName } from './labels';
import { StateBadge } from './state-badge';
import { TemporaryBadge } from './temporary-badge';

/**
 * One catalog tile: the title link is the first tab stop, the one action
 * button the second (K4). An unavailable action stays visible, disabled, with
 * its reason in the DOM before it (S5, D2).
 */
export function ExtensionTile(props: {
  card: ExtensionCardModel;
  href: string;
  busy?: boolean;
  onOpen: () => void;
  onAction: () => void;
}) {
  const reasonId = createUniqueId();
  return (
    <article
      class="flex min-w-0 flex-col gap-2 rounded-lg border border-edge-muted p-3"
      aria-busy={props.busy ? 'true' : undefined}
      data-testid="extension-tile"
      data-package={props.card.id}
    >
      <div class="flex min-w-0 items-center gap-2">
        <PuzzlePieceIcon
          class="size-5 shrink-0 text-ink-muted"
          aria-hidden="true"
        />
        <h3 class="min-w-0 flex-1 truncate text-sm font-semibold text-ink">
          <a
            href={props.href}
            class="rounded-sm focus-visible:outline-2 focus-visible:outline-accent"
            onClick={(event) => {
              if (event.metaKey || event.ctrlKey) return;
              event.preventDefault();
              props.onOpen();
            }}
          >
            {props.card.name}
          </a>
        </h3>
        <StateBadge state={props.card.state} />
      </div>
      <TemporaryBadge packageId={props.card.id} />
      <p class="line-clamp-2 text-sm text-ink-muted">{props.card.task}</p>
      <div class="mt-auto flex items-center gap-2">
        <span class="flex min-w-0 flex-1 gap-2 truncate text-xs text-ink-extra-muted">
          <span class="truncate">{props.card.publisher}</span>
          <span>{props.card.version}</span>
        </span>
        <Show when={props.card.primaryDisabled && props.card.blockedReason}>
          <span id={reasonId} class="sr-only">
            {props.card.blockedReason}
          </span>
        </Show>
        <Show
          when={!props.busy}
          fallback={
            <Spinner size="sm" label={t('extensions.progressApplying')} />
          }
        >
          <Button
            type="button"
            size="sm"
            variant={props.card.primary === 'install' ? 'primary' : 'secondary'}
            disabled={props.card.primaryDisabled}
            aria-describedby={
              props.card.primaryDisabled && props.card.blockedReason
                ? reasonId
                : undefined
            }
            aria-label={actionName(props.card.primary, props.card.name)}
            onClick={() => props.onAction()}
          >
            {actionLabel(props.card.primary)}
          </Button>
        </Show>
      </div>
    </article>
  );
}

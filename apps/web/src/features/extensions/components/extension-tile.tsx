import { t } from '@app/lib/i18n';
import { Button, Spinner } from '@ui';
import { createUniqueId, Show } from 'solid-js';
import type { ExtensionCardModel } from '../core/card-model';
import { actionLabel, actionName } from './labels';
import { PackageIcon } from './package-icon';
import { StateBadge } from './state-badge';
import { TemporaryBadge } from './temporary-badge';

/** The version, or "current → available" when an update waits. */
export function VersionText(props: { card: ExtensionCardModel }) {
  return (
    <Show
      when={props.card.availableVersion}
      fallback={<span class="tabular-nums">{props.card.version}</span>}
    >
      {(available) => (
        <span class="font-medium text-ink tabular-nums">
          <span aria-hidden="true">
            {t('extensions.versionChange', {
              from: props.card.version,
              to: available(),
            })}
          </span>
          <span class="sr-only">
            {t('extensions.versionChangeLabel', {
              from: props.card.version,
              to: available(),
            })}
          </span>
        </span>
      )}
    </Show>
  );
}

/**
 * One catalog tile: the title link is the first tab stop and covers the tile,
 * the one action button the second (K4). An unavailable action stays visible,
 * disabled, with its reason in the DOM before it (S5, D2).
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
      class="relative flex min-w-0 flex-col gap-3 rounded-2xl border border-edge-muted bg-surface p-4 transition-colors duration-120 hover:border-edge hover:bg-hover motion-reduce:transition-none"
      aria-busy={props.busy ? 'true' : undefined}
      data-testid="extension-tile"
      data-package={props.card.id}
    >
      <div class="flex min-w-0 items-start gap-3">
        <PackageIcon
          packageId={props.card.id}
          categories={props.card.categories}
        />
        <div class="min-w-0 flex-1">
          <h3 class="text-sm font-semibold text-ink wrap-anywhere">
            <a
              href={props.href}
              class="static outline-none after:absolute after:inset-0 after:rounded-2xl keyboard:focus-visible:after:ring-2 keyboard:focus-visible:after:ring-edge-focus"
              onClick={(event) => {
                if (event.metaKey || event.ctrlKey) return;
                event.preventDefault();
                props.onOpen();
              }}
            >
              {props.card.name}
            </a>
          </h3>
          <p class="mt-0.5 flex flex-wrap gap-x-2 text-xs text-ink-muted">
            <span>{props.card.publisher}</span>
            <VersionText card={props.card} />
          </p>
        </div>
      </div>
      <p class="text-[13px] leading-5 text-ink-muted">{props.card.task}</p>
      <TemporaryBadge packageId={props.card.id} />
      <Show when={props.card.primaryDisabled && props.card.blockedReason}>
        <p id={reasonId} class="text-xs text-ink">
          {props.card.blockedReason}
        </p>
      </Show>
      <div class="mt-auto flex flex-wrap items-center justify-between gap-2">
        <StateBadge state={props.card.state} />
        <div class="relative z-1 ml-auto">
          <Show
            when={!props.busy}
            fallback={
              <Spinner size="sm" label={t('extensions.progressApplying')} />
            }
          >
            <Button
              type="button"
              size="sm"
              variant={
                props.card.primary === 'install' ||
                props.card.primary === 'update'
                  ? 'primary'
                  : 'secondary'
              }
              class="touch:h-11"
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
      </div>
    </article>
  );
}

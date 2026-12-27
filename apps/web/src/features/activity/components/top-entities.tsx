import { SoupSectionHeader } from '@app/features/next-soup/soup-view/section-header';
import { formatLocale, t } from '@app/lib/i18n';
import { Tooltip } from '@ui';
import { type JSX, Show } from 'solid-js';
import type { EntityDisplay } from '../context/activity-context';
import { entityTypeLabel, entityTypeTitle } from '../core/entity-type-label';
import type { ActivityTopEntity } from '../core/event';

/**
 * The "Most active" chips as one wrapping row under the graph card, headed
 * like the feed's day sections. The view supplies the chips and hides the
 * section when there are none.
 */
export function TopEntitiesSection(props: { children: JSX.Element }) {
  return (
    <section
      class="flex min-w-0 flex-col gap-1.5"
      aria-labelledby="activity-most-active-heading"
    >
      <SoupSectionHeader class="mx-0 my-0 w-full">
        <h2 id="activity-most-active-heading">{t('activity.mostActive')}</h2>
      </SoupSectionHeader>
      <div class="flex min-w-0 flex-wrap items-center gap-1.5 px-1">
        {props.children}
      </div>
    </section>
  );
}

/**
 * One most-active entity as a pill: icon, name, action count. Without a
 * resolved display it names the kind of item and says why there is no name.
 * `onOpen` makes the pill a button.
 */
export function TopEntityChip(props: {
  entity: ActivityTopEntity;
  display?: EntityDisplay;
  onMouseDown?: JSX.EventHandler<HTMLElement, MouseEvent>;
  onOpen?: JSX.EventHandler<HTMLElement, MouseEvent>;
}) {
  const content = () => (
    <>
      <Show
        when={props.display}
        fallback={
          <span class="text-ink-muted">
            {entityTypeTitle(props.entity.entityType)}
          </span>
        }
      >
        {(display) => (
          <>
            <span class="flex shrink-0 items-center [&_svg]:size-3.5">
              {display().icon()}
            </span>
            <span class="sr-only">
              {entityTypeLabel(
                props.entity.entityType,
                display().blockOrFileType()
              )}
            </span>
            <span class="min-w-0 truncate text-ink">{display().name()}</span>
          </>
        )}
      </Show>
      <span
        aria-hidden="true"
        class="shrink-0 text-ink-extra-muted tabular-nums"
      >
        {props.entity.count.toLocaleString(formatLocale())}
      </span>
      <span class="sr-only">
        {t('activity.countActions', { count: props.entity.count })}
      </span>
    </>
  );
  return (
    <Tooltip
      as="span"
      class="inline-flex min-w-0 max-w-full"
      tabIndex={props.onOpen ? undefined : 0}
      label={props.display ? props.display.name() : t('activity.unnamedReason')}
    >
      <Show
        when={props.onOpen}
        fallback={
          <span
            class="inline-flex min-w-0 max-w-full items-center gap-1.5 rounded-full border border-edge-muted bg-surface px-2.5 py-1 text-xs"
            data-activity-top-entity
          >
            {content()}
          </span>
        }
      >
        <button
          type="button"
          class="inline-flex min-w-0 max-w-full items-center gap-1.5 rounded-full border border-edge-muted bg-surface px-2.5 py-1 text-xs hover:bg-hover/30 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent/40 touch:min-h-11"
          onMouseDown={(event) => props.onMouseDown?.(event)}
          onClick={(event) => props.onOpen?.(event)}
          data-activity-top-entity
        >
          {content()}
        </button>
      </Show>
    </Tooltip>
  );
}

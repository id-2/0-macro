import { t } from '@app/lib/i18n';
import {
  formatCompactRelativeTimestamp,
  formatDateAndTime,
} from '@entity/utils/timestamp';
import type { PropertyDefinitionDomain } from '@property/types';
import { cn, Tooltip } from '@ui';
import { createSignal, type JSX, Show } from 'solid-js';
import type { EntityDisplay } from '../context/activity-context';
import { capitalize } from '../core/capitalize';
import { entryHead, entrySize, type FeedEntry } from '../core/collapse-runs';
import { describeActionForEntity, describeRun } from '../core/describe-action';
import type { RailEnds } from '../core/feed-rows';
import { createRecordFit } from '../primitives/record-fit';
import { ActionGlyph } from './action-glyph';
import { ActionPhrase } from './action-phrase';
import { ActorName } from './actor-name';
import { EntityMention } from './entity-mention';
import { PropertyChangeText } from './property-change';

const NO_RAIL: RailEnds = { above: false, below: false };

// The record keeps its icon and a value's floor of letters (6ch). A name of
// up to 8 letters is about that wide, so it never truncates instead: a floor
// wider than the name would leave a gap after it. Either gives way when the
// line can't hold it (`createRecordFit`).
const RECORD_FLOOR_LETTERS = 8;

function recordFloor(name: string | undefined) {
  return (name?.length ?? 0) > RECORD_FLOOR_LETTERS
    ? 'min-w-[calc(6ch+1.5em)]'
    : 'shrink-0';
}

function Separator() {
  return (
    <span aria-hidden="true" class="shrink-0 text-ink-extra-muted">
      ·
    </span>
  );
}

/** Enter or Space on the focused line does what a click on it does. */
function keyboardOpen(
  label: string | undefined
): JSX.HTMLAttributes<HTMLDivElement> {
  if (!label) return {};
  return {
    role: 'link',
    tabIndex: 0,
    'aria-label': label,
    onKeyDown: (event) => {
      if (event.target !== event.currentTarget) return;
      if (event.key !== 'Enter' && event.key !== ' ') return;
      event.preventDefault();
      event.currentTarget.click();
    },
  };
}

/** The rest of the sentence when the item has a kind but no name to show. */
function UnnamedEntity(props: {
  verb: string;
  connector?: string;
  typeLabel: string;
  explained: boolean;
}) {
  return (
    <>
      <span class="shrink-0 text-ink-muted">{props.verb}</span>
      <Show when={props.connector}>
        {(connector) => (
          <span class="shrink-0 text-ink-muted">{connector()}</span>
        )}
      </Show>
      <span class="shrink-0 text-ink">{props.typeLabel}</span>
      <Show when={props.explained}>
        <Tooltip
          as="span"
          tabIndex={0}
          class="min-w-0 truncate text-ink-extra-muted"
          label={t('activity.unnamedReason')}
        >
          <span class="truncate">({t('activity.unnamed')})</span>
        </Tooltip>
      </Show>
    </>
  );
}

/**
 * Glyph-rail activity line for a single event or a collapsed run. Reads
 * "<actor> <verb> [connector] <entity> [count] · <time>" on one line; long
 * content truncates, a property change's name first, except a merge's,
 * which wraps. The glyph is a plain
 * icon; `rail` says which connector segments run from it toward the
 * neighbouring rows, so the rows read as one line with a gap around each
 * glyph. Mentions and click-to-open handlers arrive already resolved so this
 * leaf stays presentational. `openLabel` makes the line a keyboard target
 * that does what a click does. `compact` is the side panel's density;
 * `propertyValuesBelow` leaves a property change's values, and beside a
 * record its name too, to a caller that lists them under the line.
 */
export function ActivityTimelineRow(props: {
  entry: FeedEntry;
  actorName?: string;
  /** The actor is the reader, so the sentence speaks to them. */
  viewer?: boolean;
  showActor?: boolean;
  compact?: boolean;
  rail?: RailEnds;
  display?: EntityDisplay;
  /** The kind of item, said before its name or, without a display, instead of it. */
  typeLabel?: string;
  /** `typeLabel` as the object of the viewer's own verb. */
  typeObjectLabel?: string;
  /** Explains that this kind of item never has a name here. */
  unnamed?: boolean;
  propertyDefinition?: PropertyDefinitionDomain;
  propertyValueLabel?: (raw: unknown) => string | undefined;
  propertyValuesBelow?: boolean;
  rowProps?: JSX.HTMLAttributes<HTMLDivElement>;
  openLabel?: string;
}) {
  const showActor = () => props.showActor !== false;
  const actorName = () => props.actorName ?? '';
  const rail = () => props.rail ?? NO_RAIL;
  const head = () => entryHead(props.entry);
  const described = () => describeRun(props.entry);
  const action = () => described().action;
  // Without its actor a line says what happened, not what "you" did.
  const viewer = () => props.viewer === true && showActor();
  const parts = () => describeActionForEntity(action(), viewer());
  const propertyChange = () => {
    const current = action();
    return current.kind === 'property-changed' ? current : undefined;
  };
  // With its property named below, a change's line reads "changed <record>".
  const connector = () =>
    props.display && propertyChange() && props.propertyValuesBelow
      ? undefined
      : parts().connector;
  const typeLabel = () =>
    viewer() && !connector()
      ? (props.typeObjectLabel ?? props.typeLabel)
      : props.typeLabel;
  // Rows with a named entity, and property runs anywhere, take the count as
  // a suffix ("… 5 times", "… 3 changes"); a plain phrase without an entity
  // folds it in instead ("made 5 edits").
  const countSuffix = () => {
    const { countLabel, countShort } = described();
    return (props.display || propertyChange()) && countLabel && countShort
      ? { label: countLabel, short: countShort }
      : undefined;
  };
  // A merge's line names what tells namesakes apart (an address, a domain),
  // so it wraps instead of cutting that off.
  const wraps = () => action().kind === 'record-merged';
  const [line, setLine] = createSignal<HTMLElement>();
  const [record, setRecord] = createSignal<HTMLElement>();
  const [count, setCount] = createSignal<HTMLElement>();
  createRecordFit(line, record, count);

  return (
    <div
      class={cn(
        'flex items-stretch',
        props.compact
          ? 'gap-1.5 text-xs'
          : 'mx-1 w-[calc(100%-0.5rem)] gap-2 px-2 text-sm'
      )}
      data-activity-row
      data-activity-action={action().kind}
      data-activity-run-size={entrySize(props.entry)}
    >
      <div
        class={cn(
          'flex shrink-0 flex-col items-center',
          props.compact ? 'w-3.5' : 'w-4'
        )}
      >
        <span
          aria-hidden
          class={cn(
            'mb-[3px] w-px flex-1 bg-edge-muted',
            !rail().above && 'invisible'
          )}
          data-activity-rail="above"
        />
        <ActionGlyph
          action={action()}
          class={cn(
            'shrink-0 text-ink-muted',
            props.compact ? 'size-3.5' : 'size-4'
          )}
        />
        <span
          aria-hidden
          class={cn(
            'mt-[3px] w-px flex-1 bg-edge-muted',
            !rail().below && 'invisible'
          )}
          data-activity-rail="below"
        />
      </div>
      <div
        {...props.rowProps}
        {...keyboardOpen(props.openLabel)}
        class={cn(
          'flex min-w-0 flex-1 items-center whitespace-nowrap rounded-lg hover:bg-hover/30 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent/40',
          props.compact
            ? 'min-h-8 gap-1 px-1'
            : 'min-h-10 gap-1.5 px-2 touch:min-h-11',
          wraps() && 'py-1'
        )}
      >
        <Show when={showActor()}>
          <span class="shrink-0 font-medium text-ink">
            <ActorName
              name={
                actorName() &&
                t(
                  viewer() ? 'activityYou.actorPrefix' : 'activity.actorPrefix',
                  {
                    name: actorName(),
                  }
                )
              }
            />
          </span>
        </Show>
        {/* The sentence gives way in order: a property change's name
            truncates to its first letters, then its values and the entity
            name share what is left down to their first letters (the entity
            keeping its icon), then the entity name alone, down to its icon
            and an ellipsis, then the property's first letters or "a
            property", then the sentence clips at its right edge. The
            actor, the count and the time outside this box always stay. */}
        <span
          ref={setLine}
          class={cn(
            'flex min-w-0 max-w-max flex-1 items-center overflow-hidden',
            props.compact ? 'gap-1' : 'gap-1.5'
          )}
        >
          <Show
            when={props.display}
            fallback={
              <Show
                when={!props.typeLabel || propertyChange()}
                fallback={
                  <UnnamedEntity
                    verb={showActor() ? parts().verb : capitalize(parts().verb)}
                    connector={parts().connector}
                    typeLabel={typeLabel() ?? ''}
                    explained={props.unnamed === true}
                  />
                }
              >
                <span
                  class={cn(
                    'min-w-0 text-ink-muted',
                    wraps() ? 'whitespace-normal wrap-anywhere' : 'truncate'
                  )}
                >
                  <ActionPhrase
                    action={action()}
                    count={entrySize(props.entry)}
                    propertyDefinition={props.propertyDefinition}
                    propertyValueLabel={props.propertyValueLabel}
                    propertyValuesBelow={props.propertyValuesBelow}
                    capitalize={!showActor()}
                    viewer={viewer()}
                  />
                </span>
              </Show>
            }
          >
            {(display) => (
              <>
                <span
                  class={cn(
                    'text-ink-muted',
                    propertyChange() ? 'contents' : 'shrink-0'
                  )}
                >
                  <Show
                    when={propertyChange()}
                    fallback={
                      showActor() ? parts().verb : capitalize(parts().verb)
                    }
                  >
                    {(change) => (
                      <PropertyChangeText
                        action={change()}
                        definition={props.propertyDefinition}
                        valueLabel={props.propertyValueLabel}
                        valuesBelow={props.propertyValuesBelow}
                        nameBelow={props.propertyValuesBelow}
                        beforeRecord
                        capitalize={!showActor()}
                        viewer={viewer()}
                        class="contents"
                      />
                    )}
                  </Show>
                </span>
                <Show when={connector()}>
                  {(connector) => (
                    <span class="shrink-0 text-ink-muted">{connector()}</span>
                  )}
                </Show>
                <Show when={typeLabel()}>
                  {(label) => (
                    <span class="sr-only shrink-0 text-ink-extra-muted @2xl/u-list:not-sr-only">
                      {label()}
                    </span>
                  )}
                </Show>
                <span
                  ref={setRecord}
                  class={cn('truncate', recordFloor(display().name()))}
                >
                  <EntityMention
                    entityId={head().entityId}
                    display={display()}
                  />
                </span>
              </>
            )}
          </Show>
        </span>
        <Show when={countSuffix()}>
          {(suffix) => (
            <>
              <Show when={propertyChange()}>
                <Separator />
              </Show>
              <span ref={setCount} class="group/count shrink-0 text-ink-muted">
                <span class="group-data-[short]/count:sr-only">
                  {suffix().label}
                </span>
                <span
                  aria-hidden="true"
                  class="hidden group-data-[short]/count:inline"
                >
                  {suffix().short}
                </span>
              </span>
            </>
          )}
        </Show>
        <span class="flex shrink-0 items-center gap-1 text-ink-extra-muted">
          <Separator />
          <time
            dateTime={head().occurredAt}
            title={formatDateAndTime(head().occurredAt)}
          >
            {formatCompactRelativeTimestamp(head().occurredAt)}
          </time>
        </span>
      </div>
    </div>
  );
}

/**
 * Lines under an activity row (a change's options, a merge's dropped
 * values), indented to the row's text, with the rail running past to the
 * next row. `contentProps` makes them open what the row opens.
 */
export function ActivityRowDetail(props: {
  compact?: boolean;
  railBelow: boolean;
  contentProps?: JSX.HTMLAttributes<HTMLDivElement>;
  children: JSX.Element;
}) {
  return (
    <div
      class={cn(
        'flex items-stretch',
        props.compact
          ? 'gap-1.5 text-xs'
          : 'mx-1 w-[calc(100%-0.5rem)] gap-2 px-2 text-sm'
      )}
    >
      <span
        class={cn(
          'flex shrink-0 justify-center',
          props.compact ? 'w-3.5' : 'w-4'
        )}
      >
        <span
          aria-hidden
          class={cn('w-px bg-edge-muted', !props.railBelow && 'invisible')}
        />
      </span>
      <div
        {...props.contentProps}
        class={cn(
          'min-w-0 flex-1 pb-1.5 text-ink-muted',
          props.compact ? 'px-1' : 'px-2'
        )}
      >
        {props.children}
      </div>
    </div>
  );
}

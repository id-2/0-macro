import { t } from '@app/lib/i18n';
import { PropertyValueIcon } from '@property/component/propertyValue/PropertyValueIcon';
import { TagDot } from '@property/tags/TagDot';
import type { PropertyDefinitionDomain } from '@property/types';
import { propertyDisplayName } from '@property/utils/system-labels';
import { cn, Tooltip } from '@ui';
import { For, Show } from 'solid-js';
import { capitalize } from '../core/capitalize';
import type { ActivityAction } from '../core/event';
import {
  propertyValueLabel,
  type SelectOptionEntry,
  selectOptionEntries,
} from '../queries/property-value';

export type PropertyChangedAction = Extract<
  ActivityAction,
  { kind: 'property-changed' }
>;

/**
 * The action when it is a property change whose values don't fit the side
 * panel's line: several options on a side, or a value on both.
 */
export function crowdedChange(
  action: ActivityAction,
  definition: PropertyDefinitionDomain | undefined
): PropertyChangedAction | undefined {
  if (action.kind !== 'property-changed') return undefined;
  const several = [action.from, action.to].some(
    (raw) => (selectOptionEntries(raw, definition)?.length ?? 0) > 1
  );
  const sides = changeSides(action, definition);
  return several || (sides.from && sides.to) ? action : undefined;
}

/** A property's name in the interface language; undefined for a deleted one. */
export function changedPropertyName(
  definition: PropertyDefinitionDomain | undefined
): string | undefined {
  return definition && propertyDisplayName(definition);
}

/** Property names up to this long, every built-in one, stay whole by a record. */
const SHORT_NAME = 22;

function changeSides(
  action: PropertyChangedAction,
  definition: PropertyDefinitionDomain | undefined,
  valueLabel?: (raw: unknown) => string | undefined
) {
  const label = (raw: unknown) =>
    valueLabel?.(raw) ?? propertyValueLabel(raw, definition);
  const cleared = action.to === null || action.to === undefined;
  return {
    cleared,
    from: label(action.from) !== undefined,
    to: !cleared && label(action.to) !== undefined,
  };
}

/**
 * "changed Status: In Progress → Completed" — the property-changed verb
 * phrase with the definition name and value labels resolved. Select values
 * render as the property system's option pills (system option icons, tag
 * colors); scalars render as text. Falls back word by word: unknown
 * definition → "a property", unlabelable values → plain "changed"/"cleared"
 * wording. `from` is rendered only when the source event carried it (most
 * producers don't yet). Stays on one line and never wraps: when it runs out
 * of room the property name truncates first (down to 3ch), then the values
 * (down to 6ch). "a property" is not a name and keeps its words; it, like a
 * name's first letters, shortens only once the record is down to its icon
 * and an ellipsis (`createRecordFit`). With
 * `valuesBelow` it stops at the name, for a caller that lists the values
 * under the line with `PropertyChangeValues`, and with `nameBelow` at the
 * verb, for one that lists the name there too. `class`
 * restyles its box: `contents` puts its words in the caller's flex line, so
 * the line clips them at its edge instead of one drawing over the next.
 */
export function PropertyChangeText(props: {
  action: PropertyChangedAction;
  definition: PropertyDefinitionDomain | undefined;
  capitalize?: boolean;
  /** The reader made the change, so the verb speaks to them. */
  viewer?: boolean;
  class?: string;
  valueLabel?: (raw: unknown) => string | undefined;
  valuesBelow?: boolean;
  /** The caller names the property under the line, with its values. */
  nameBelow?: boolean;
  /** A record after the change gives way before a short property name does. */
  beforeRecord?: boolean;
}) {
  const definition = () => props.definition;
  const sides = () => changeSides(props.action, definition(), props.valueLabel);
  const verb = () => {
    const said = props.viewer ? 'activityYou' : 'activity';
    return sides().cleared && !props.nameBelow
      ? t(`${said}.propertyCleared`)
      : t(`${said}.propertyChangedShort`);
  };
  const hasFrom = () => !props.valuesBelow && sides().from;
  const hasTo = () => !props.valuesBelow && sides().to;
  const optionIds = (raw: unknown) =>
    selectOptionEntries(raw, definition())?.map((entry) => entry.id) ?? [];
  // Each side leads with an option the other side lacks, so adding or
  // removing one option names that option rather than the oldest pick.
  const leadOf = (raw: unknown, other: unknown) => {
    const others = new Set(optionIds(other));
    return optionIds(raw).find((id) => !others.has(id));
  };

  return (
    <span
      class={cn(
        'inline-flex min-w-0 max-w-full items-center gap-1',
        props.class
      )}
    >
      <span class="shrink-0">
        {props.capitalize ? capitalize(verb()) : verb()}
      </span>
      <Show when={!props.nameBelow}>
        <Show
          when={changedPropertyName(definition())}
          fallback={
            <span
              class="shrink-0 truncate font-medium text-ink"
              data-activity-gives-way-last
            >
              {t('activity.propertyUnnamed')}
            </span>
          }
        >
          {(name) => (
            <span
              class={cn(
                'truncate font-medium text-ink',
                props.beforeRecord && name().length <= SHORT_NAME
                  ? 'shrink-0'
                  : 'min-w-[3ch] shrink-[1000]'
              )}
              data-activity-gives-way-last
            >
              {name()}
            </span>
          )}
        </Show>
      </Show>
      <Show when={hasFrom()}>
        <span class="shrink-0">{t('activity.propertyFrom')}</span>
        <PropertyValueDisplay
          raw={props.action.from}
          lead={leadOf(props.action.from, props.action.to)}
          definition={definition()}
          valueLabel={props.valueLabel}
        />
      </Show>
      <Show when={hasTo()}>
        <span class="shrink-0">{t('activity.propertyTo')}</span>
        <PropertyValueDisplay
          raw={props.action.to}
          lead={leadOf(props.action.to, props.action.from)}
          definition={definition()}
          valueLabel={props.valueLabel}
        />
      </Show>
    </span>
  );
}

/**
 * A change's values in full, a line per side ("from …", "to …"), each option
 * a pill, for under a line too narrow to hold them. `named` puts the
 * property's name before them, and "cleared" for a value taken away; a long
 * name wraps within its column.
 */
export function PropertyChangeValues(props: {
  action: PropertyChangedAction;
  definition: PropertyDefinitionDomain | undefined;
  valueLabel?: (raw: unknown) => string | undefined;
  /** Leads with the property's name, for a line that leaves it out. */
  named?: boolean;
}) {
  const sides = () =>
    changeSides(props.action, props.definition, props.valueLabel);
  return (
    <div
      class={cn(
        'grid items-baseline gap-x-1.5 gap-y-1',
        props.named
          ? 'grid-cols-[fit-content(45%)_auto_minmax(0,1fr)]'
          : 'grid-cols-[auto_minmax(0,1fr)]'
      )}
      data-activity-property-values
    >
      <Show when={props.named}>
        <span class="row-span-2 min-w-0 wrap-anywhere font-medium text-ink">
          {changedPropertyName(props.definition) ??
            t('activity.propertyUnnamed')}
        </span>
      </Show>
      <Show when={sides().from}>
        <span>{t('activity.propertyFrom')}</span>
        <PropertyValueList
          raw={props.action.from}
          definition={props.definition}
          valueLabel={props.valueLabel}
        />
      </Show>
      <Show when={sides().to}>
        <span>{t('activity.propertyTo')}</span>
        <PropertyValueList
          raw={props.action.to}
          definition={props.definition}
          valueLabel={props.valueLabel}
        />
      </Show>
      <Show when={props.named && sides().cleared}>
        <span class="col-span-2">{t('activity.propertyClearedBelow')}</span>
      </Show>
    </div>
  );
}

/** Every option of a stored value as a pill, long labels wrapping; else its text. */
function PropertyValueList(props: {
  raw: unknown;
  definition: PropertyDefinitionDomain | undefined;
  valueLabel?: (raw: unknown) => string | undefined;
}) {
  return (
    <Show
      when={selectOptionEntries(props.raw, props.definition)}
      fallback={
        <span class="min-w-0 wrap-anywhere font-medium text-ink">
          {props.valueLabel?.(props.raw) ??
            propertyValueLabel(props.raw, props.definition)}
        </span>
      }
    >
      {(entries) => (
        <span class="flex min-w-0 flex-wrap items-center gap-1">
          <For each={entries()}>
            {(entry) => (
              <OptionPill entry={entry} class="max-w-full rounded-lg" wrap />
            )}
          </For>
        </span>
      )}
    </Show>
  );
}

/**
 * One stored property value: select options as the house option pills
 * (system option icon or tag color dot + label), everything else as text.
 * Several options show the `lead` option (else the first) as a pill and a
 * "+N" for the rest, so a long multi-select still reads on one line; a
 * tooltip on both names every option, and screen readers hear the rest.
 * A long first option keeps a few letters however short the line runs.
 */
function PropertyValueDisplay(props: {
  raw: unknown;
  lead?: string;
  definition: PropertyDefinitionDomain | undefined;
  valueLabel?: (raw: unknown) => string | undefined;
}) {
  const options = () => {
    const entries = selectOptionEntries(props.raw, props.definition);
    const lead = entries?.find((entry) => entry.id === props.lead);
    return lead && entries
      ? [lead, ...entries.filter((entry) => entry !== lead)]
      : entries;
  };
  const labels = (entries: SelectOptionEntry[]) =>
    entries.map((entry) => entry.label).join(', ');
  const text = () =>
    props.valueLabel?.(props.raw) ??
    propertyValueLabel(props.raw, props.definition);

  return (
    <Show
      when={options()}
      fallback={
        <span class={cn('truncate font-medium text-ink', keepsLetters(text()))}>
          {text()}
        </span>
      }
    >
      {(entries) => (
        <Show
          when={entries().length > 1}
          fallback={<FirstOptionPill entry={entries()[0]} />}
        >
          <Tooltip
            as="span"
            tabIndex={0}
            class={cn(
              'gap-1 text-xs',
              entries()[0].label.length > SHORT_LABEL
                ? 'min-w-[calc(6ch+1.5rem)]'
                : 'shrink-0'
            )}
            label={labels(entries())}
          >
            <FirstOptionPill entry={entries()[0]} />
            <span
              aria-hidden
              class="inline-flex h-4 min-w-4 shrink-0 items-center justify-center rounded-full bg-active px-1 text-xxs"
            >
              +{entries().length - 1}
            </span>
          </Tooltip>
          <span class="sr-only">{`, ${labels(entries().slice(1))}`}</span>
        </Show>
      )}
    </Show>
  );
}

/** Labels this short never truncate; longer ones keep their first letters. */
const SHORT_LABEL = 4;

function keepsLetters(label: string | undefined) {
  return (label?.length ?? 0) > SHORT_LABEL ? 'min-w-[6ch]' : 'shrink-0';
}

function FirstOptionPill(props: { entry: SelectOptionEntry }) {
  return (
    <Show when={props.entry} keyed>
      {(entry) => (
        <OptionPill
          entry={entry}
          class={cn('max-w-[20ch]', keepsLetters(entry.label))}
        />
      )}
    </Show>
  );
}
/** An option as a pill; `wrap` lets a long label run onto more lines. */
function OptionPill(props: {
  entry: SelectOptionEntry;
  class: string;
  wrap?: boolean;
}) {
  return (
    <span
      class={cn(
        'inline-flex min-w-0 items-center gap-1 rounded-full px-1.5 py-0.5 text-ink text-xs leading-tight ring ring-edge-muted/50 ring-inset',
        props.class
      )}
    >
      <PropertyValueIcon
        optionId={props.entry.id}
        status={props.entry.status}
        class="size-3 shrink-0"
      />
      <Show when={props.entry.color}>
        {(color) => <TagDot color={color()} class="size-2" />}
      </Show>
      <span class={props.wrap ? 'min-w-0 wrap-anywhere' : 'truncate'}>
        {props.entry.label}
      </span>
    </span>
  );
}

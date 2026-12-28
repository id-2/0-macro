import { formatLocale, t } from '@app/lib/i18n';
import { lazyNamed } from '@core/util/lazyNamed';
import CalendarIcon from '@icon/system/regular/calendar-dots.svg';
import Timeline from '@icon/system/regular/chart-gantt.svg';
import Check from '@icon/system/regular/check.svg';
import Lanes from '@icon/system/regular/columns.svg';
import EndIcon from '@icon/system/regular/flag.svg';
import Board from '@icon/system/regular/frame-corners.svg';
import Funnel from '@icon/system/regular/funnel.svg';
import GraphIcon from '@icon/system/regular/graph.svg';
import PivotIcon from '@icon/system/regular/grid-four.svg';
import Kanban from '@icon/system/regular/kanban.svg';
import OutlineIcon from '@icon/system/regular/list-bullets.svg';
import MapPin from '@icon/system/regular/map-pin.svg';
import Sum from '@icon/system/regular/sigma.svg';
import Adjust from '@icon/system/regular/sliders-horizontal.svg';
import Ascending from '@icon/system/regular/sort-ascending.svg';
import Descending from '@icon/system/regular/sort-descending.svg';
import Gallery from '@icon/system/regular/squares-four.svg';
import Stack from '@icon/system/regular/stack.svg';
import Table from '@icon/system/regular/table.svg';
import MindMap from '@icon/system/regular/tree-structure.svg';
import { Key } from '@solid-primitives/keyed';
import { createElementSize } from '@solid-primitives/resize-observer';
import { Button, Dropdown, Input, Tabs } from '@ui';
import {
  batch,
  createMemo,
  createSignal,
  For,
  type JSX,
  Match,
  onCleanup,
  Show,
  Suspense,
  Switch,
} from 'solid-js';
import { Dynamic } from 'solid-js/web';
import type { BoardHost } from '../primitives/create-board-editor';
import {
  BlockCard,
  BlockTags,
  displayField,
  EditBlock,
  OpenBlock,
} from './BlockCard';
import { BlockGraph } from './BlockGraph';
import {
  BlockCalendar,
  BlockKanban,
  BlockLanes,
  BlockMindMap,
  BlockOutlineList,
  BlockTimeline,
  type LayoutProps,
} from './BlockLayouts';
import { BlockPivot } from './BlockPivot';
import { BlockReferenceButton } from './BlockReferences';
import { BlockRuleEditor } from './BlockRuleEditor';
import { BlockScroll } from './BlockScroll';
import { BlockWhiteboard } from './BlockWhiteboard';
import { fieldsOfType, kanbanField, viewDateField } from './block-layouts';
import { placedRows, viewPlaceField } from './block-places';
import {
  BLOCK_LAYOUTS,
  type BlockLayout,
  type BlockViewConfig,
  type BlockViewRow,
  type CardPosition,
  projectBlocks,
  SOURCE_ORDER_LAYOUTS,
} from './block-views';

export {
  type BlockViewConfig,
  type BlockViewRow,
  defaultBlockViewConfig,
} from './block-views';

// The map library is large, and most readers never open a map.
const BlockMap = lazyNamed(() => import('./BlockMap'), 'BlockMap');

type ViewProps = LayoutProps & {
  rows: readonly BlockViewRow[];
  config: BlockViewConfig;
  /** Changes the view; without it the view is shown without its controls. */
  onConfig?: (next: BlockViewConfig) => void;
  onEditingRules?: (editing: boolean) => void;
  onMove?: (row: BlockViewRow, point: CardPosition) => void;
  board?: BoardHost;
};

/** How each layout is offered, in registry order. */
const LAYOUTS: Record<
  BlockLayout,
  { label: () => string; icon: (props: { class?: string }) => JSX.Element }
> = {
  table: { label: () => t('markdownEditor.viewTable'), icon: Table },
  gallery: { label: () => t('markdownEditor.viewGallery'), icon: Gallery },
  kanban: { label: () => t('markdownEditor.viewKanban'), icon: Kanban },
  outline: { label: () => t('markdownEditor.viewOutline'), icon: OutlineIcon },
  calendar: {
    label: () => t('markdownEditor.viewCalendar'),
    icon: CalendarIcon,
  },
  timeline: { label: () => t('markdownEditor.viewTimeline'), icon: Timeline },
  graph: { label: () => t('markdownEditor.viewGraph'), icon: GraphIcon },
  board: { label: () => t('markdownEditor.viewBoard'), icon: Board },
  lanes: { label: () => t('markdownEditor.viewLanes'), icon: Lanes },
  mindmap: { label: () => t('markdownEditor.viewMindMap'), icon: MindMap },
  pivot: { label: () => t('markdownEditor.viewPivot'), icon: PivotIcon },
  map: { label: () => t('markdownEditor.viewMap'), icon: MapPin },
};

type Choice = { id: string; label: string };

function Options(props: {
  label: string;
  icon: JSX.Element;
  choices: Choice[];
  value: string;
  onChange: (value: string) => void;
  children?: JSX.Element;
}) {
  const hint = () =>
    props.choices.find((c) => c.id === props.value)?.label ?? props.label;
  return (
    <Dropdown>
      <Dropdown.Trigger
        variant={props.value ? 'secondary' : 'ghost'}
        size="icon-sm"
        aria-label={props.label}
        tooltip={props.value ? hint() : props.label}
      >
        {props.icon}
      </Dropdown.Trigger>
      <Dropdown.Content class="min-w-44 max-w-[min(20rem,90vw)] max-h-[60dvh] overflow-y-auto">
        <Dropdown.Group>
          <Dropdown.GroupLabel>{props.label}</Dropdown.GroupLabel>
          <Dropdown.RadioGroup value={props.value} onChange={props.onChange}>
            <For each={props.choices}>
              {(choice) => (
                <Dropdown.RadioItem value={choice.id} closeOnSelect>
                  <span class="min-w-0 grow truncate">{choice.label}</span>
                  <Dropdown.ItemIndicator>
                    <Check class="size-4" />
                  </Dropdown.ItemIndicator>
                </Dropdown.RadioItem>
              )}
            </For>
          </Dropdown.RadioGroup>
        </Dropdown.Group>
        {props.children}
      </Dropdown.Content>
    </Dropdown>
  );
}

function Toolbar(
  props: Pick<ViewProps, 'config'> & {
    onConfig: (next: BlockViewConfig) => void;
    fields: string[];
    dates: string[];
    numbers: string[];
    places: string[];
    tags: string[];
    onRules: () => void;
  }
) {
  const layout = () => props.config.layout;
  const dated = () => layout() === 'calendar' || layout() === 'timeline';
  // A map is offered only for blocks that can be placed on one.
  const layouts = () =>
    BLOCK_LAYOUTS.filter(
      (id) => id !== 'map' || props.places.length > 0 || layout() === 'map'
    );
  let toolbar!: HTMLDivElement;
  const size = createElementSize(() => toolbar);
  const update = (change: Partial<BlockViewConfig>) =>
    props.onConfig({ ...props.config, ...change });
  const propertyChoices = () => [
    { id: 'tag', label: t('markdownEditor.viewFirstTag') },
    ...props.fields.map((label) => ({ id: `field:${label}`, label })),
    ...(props.config.rules?.formulas.map((f) => ({
      id: 'calc:' + f.name,
      label: 'ƒ ' + f.name,
    })) ?? []),
  ];
  return (
    <div
      ref={toolbar}
      class="flex shrink-0 flex-wrap items-center gap-2 border-b border-edge-muted px-3 py-2"
    >
      {/* Every layout as a tab needs about 420 px without labels, and about
          1400 px with the longest ones. */}
      <Show
        when={(size.width ?? 0) >= 560}
        fallback={
          <Options
            label={t('markdownEditor.viewLayout')}
            icon={
              <Dynamic
                component={LAYOUTS[props.config.layout].icon}
                class="size-4 touch:size-5"
              />
            }
            choices={layouts().map((id) => ({
              id,
              label: LAYOUTS[id].label(),
            }))}
            value={props.config.layout}
            onChange={(layout) => {
              const next = BLOCK_LAYOUTS.find((id) => id === layout);
              if (next) update({ layout: next });
            }}
          />
        }
      >
        <Tabs<BlockLayout>
          size="sm"
          touch="grouped"
          iconOnly={(size.width ?? 0) < 1440}
          aria-label={t('markdownEditor.viewLayout')}
          options={layouts().map((value) => ({
            value,
            label: LAYOUTS[value].label(),
            icon: LAYOUTS[value].icon,
          }))}
          value={props.config.layout}
          onChange={(layout) => update({ layout })}
        />
      </Show>
      {/* A graph has only the open document's links to draw. */}
      <Show when={layout() !== 'graph'}>
        <Tabs<'document' | 'workspace'>
          size="sm"
          touch="grouped"
          aria-label={t('markdownEditor.viewScope')}
          options={[
            { value: 'document', label: t('markdownEditor.viewScopeDocument') },
            {
              value: 'workspace',
              label: t('markdownEditor.viewScopeWorkspace'),
            },
          ]}
          value={props.config.scope ?? 'document'}
          onChange={(scope) =>
            update({ scope: scope === 'workspace' ? scope : undefined })
          }
        />
      </Show>
      <div
        class="min-w-0 grow basis-36"
        classList={{ 'order-last basis-full': (size.width ?? 0) < 430 }}
      >
        <Input
          size="sm"
          type="search"
          aria-label={t('markdownEditor.viewSearch')}
          placeholder={t('markdownEditor.viewSearch')}
          value={props.config.query}
          onInput={(event) => update({ query: event.currentTarget.value })}
        />
      </div>
      <div class="ml-auto flex items-center gap-1">
        <Button
          variant={props.config.rules ? 'secondary' : 'ghost'}
          size="icon-sm"
          aria-label={t('markdownEditor.rulesTitle')}
          tooltip={t('markdownEditor.rulesTitle')}
          onClick={props.onRules}
        >
          <Adjust class="size-4 touch:size-5" />
        </Button>
        <Options
          label={t('markdownEditor.viewTags')}
          icon={<Funnel class="size-4 touch:size-5" />}
          choices={[
            { id: '', label: t('markdownEditor.viewAllTags') },
            ...props.tags.map((tag) => ({ id: tag, label: tag })),
          ]}
          value={props.config.tag}
          onChange={(tag) => update({ tag })}
        />
        <Show when={dated()}>
          <Options
            label={t('markdownEditor.viewDateField')}
            icon={<CalendarIcon class="size-4 touch:size-5" />}
            choices={props.dates.map((name) => ({ id: name, label: name }))}
            value={viewDateField(props.config, props.dates)}
            onChange={(date) => update({ date })}
          />
        </Show>
        <Show when={layout() === 'map'}>
          <Options
            label={t('markdownEditor.viewPlaceField')}
            icon={<MapPin class="size-4 touch:size-5" />}
            choices={props.places.map((name) => ({ id: name, label: name }))}
            value={viewPlaceField(props.config, props.places)}
            onChange={(place) => update({ place })}
          />
        </Show>
        <Show when={layout() === 'timeline'}>
          <Options
            label={t('markdownEditor.viewEndField')}
            icon={<EndIcon class="size-4 touch:size-5" />}
            choices={[
              { id: '', label: t('markdownEditor.viewNoEnd') },
              ...props.dates.map((name) => ({ id: name, label: name })),
            ]}
            value={props.config.end ?? ''}
            onChange={(end) => update({ end: end || undefined })}
          />
        </Show>
        <Show
          when={
            layout() === 'table' ||
            layout() === 'gallery' ||
            layout() === 'kanban' ||
            layout() === 'pivot'
          }
        >
          <Options
            label={
              layout() === 'kanban'
                ? t('markdownEditor.viewColumns')
                : layout() === 'pivot'
                  ? t('markdownEditor.viewPivotRows')
                  : t('markdownEditor.viewGroup')
            }
            icon={<Stack class="size-4 touch:size-5" />}
            choices={[
              { id: '', label: t('markdownEditor.viewNoGroup') },
              ...propertyChoices(),
            ]}
            value={props.config.group}
            onChange={(group) => update({ group })}
          />
        </Show>
        <Show when={layout() === 'pivot'}>
          <Options
            label={t('markdownEditor.viewColumns')}
            icon={<Lanes class="size-4 touch:size-5" />}
            choices={[
              { id: '', label: t('markdownEditor.viewNoGroup') },
              ...propertyChoices(),
            ]}
            value={props.config.columns ?? ''}
            onChange={(columns) => update({ columns: columns || undefined })}
          />
          <Options
            label={t('markdownEditor.viewPivotValues')}
            icon={<Sum class="size-4 touch:size-5" />}
            choices={[
              { id: '', label: t('markdownEditor.viewPivotCount') },
              ...props.numbers.map((name) => ({
                id: name,
                label: t('markdownEditor.viewPivotSum', { name }),
              })),
            ]}
            value={props.config.measure ?? ''}
            onChange={(measure) => update({ measure: measure || undefined })}
          />
        </Show>
        <Show
          when={!SOURCE_ORDER_LAYOUTS.has(layout()) && layout() !== 'timeline'}
        >
          <Options
            label={t('markdownEditor.viewSort')}
            icon={
              props.config.descending ? (
                <Descending class="size-4 touch:size-5" />
              ) : (
                <Ascending class="size-4 touch:size-5" />
              )
            }
            choices={[
              { id: '', label: t('markdownEditor.viewOriginal') },
              { id: 'text', label: t('markdownEditor.viewBlock') },
              ...propertyChoices(),
            ]}
            value={props.config.sort}
            onChange={(sort) =>
              update({ sort, descending: !!sort && props.config.descending })
            }
          >
            <Show when={props.config.sort}>
              <Dropdown.Separator />
              <Dropdown.RadioGroup
                value={props.config.descending ? 'desc' : 'asc'}
                onChange={(value) => update({ descending: value === 'desc' })}
              >
                <Dropdown.RadioItem value="asc" closeOnSelect>
                  <Ascending class="size-4 touch:size-5" />
                  {t('markdownEditor.viewAscending')}
                  <Dropdown.ItemIndicator>
                    <Check class="size-4 touch:size-5" />
                  </Dropdown.ItemIndicator>
                </Dropdown.RadioItem>
                <Dropdown.RadioItem value="desc" closeOnSelect>
                  <Descending class="size-4 touch:size-5" />
                  {t('markdownEditor.viewDescending')}
                  <Dropdown.ItemIndicator>
                    <Check class="size-4 touch:size-5" />
                  </Dropdown.ItemIndicator>
                </Dropdown.RadioItem>
              </Dropdown.RadioGroup>
            </Show>
          </Options>
        </Show>
      </div>
    </div>
  );
}

function BlockTable(
  props: Pick<ViewProps, 'rows' | 'onOpen' | 'onEdit'> & {
    fields: string[];
    formulas: string[];
  }
) {
  return (
    <table class="w-full border-collapse text-start text-sm">
      <thead class="sticky top-0 z-1 bg-surface text-xs text-ink-muted">
        <tr class="border-b border-edge-muted">
          <th scope="col" class="min-w-40 px-3 py-2 text-start font-medium">
            {t('markdownEditor.viewBlock')}
          </th>
          <th scope="col" class="min-w-24 px-3 py-2 text-start font-medium">
            {t('markdownEditor.viewTags')}
          </th>
          <For each={props.fields}>
            {(name) => (
              <th
                scope="col"
                class="min-w-24 max-w-52 px-3 py-2 text-start font-medium wrap-anywhere"
              >
                {name}
              </th>
            )}
          </For>
          <For each={props.formulas}>
            {(name) => (
              <th
                scope="col"
                class="min-w-24 max-w-52 px-3 py-2 text-end font-medium wrap-anywhere"
              >
                ƒ {name}
              </th>
            )}
          </For>
        </tr>
      </thead>
      <tbody>
        <Key each={props.rows} by="key">
          {(row) => (
            <tr class="border-b border-edge-muted last:border-0 not-touch:hover:bg-inset">
              <th scope="row" class="max-w-md px-1 py-1 font-normal">
                <div class="flex items-center">
                  <div class="min-w-0 grow">
                    <OpenBlock row={row()} onOpen={props.onOpen} />
                  </div>
                  <BlockReferenceButton row={row()} />
                  <EditBlock row={row()} onEdit={props.onEdit} />
                </div>
              </th>
              <td class="max-w-52 px-3 py-1">
                <div class="flex flex-wrap items-center gap-1">
                  <BlockTags tags={row().tags} />
                </div>
              </td>
              <For each={props.fields}>
                {(name) => (
                  <td class="max-w-64 px-3 py-1 text-ink-muted wrap-anywhere">
                    {displayField(row(), name)}
                  </td>
                )}
              </For>
              <For each={props.formulas}>
                {(name) => (
                  <td class="max-w-64 px-3 py-1 text-end tabular-nums">
                    {row().calculations?.[name]?.toLocaleString(
                      formatLocale(),
                      { maximumSignificantDigits: 15 }
                    ) ?? '—'}
                  </td>
                )}
              </For>
            </tr>
          )}
        </Key>
      </tbody>
    </table>
  );
}

const PAGE_SIZE = 60;
const FIELD_PAGE_SIZE = 24;

export function BlockViews(props: ViewProps) {
  let section!: HTMLElement;
  const [editing, setEditing] = createSignal<BlockViewConfig>();
  const active = () => editing() === props.config;
  function editRules(start: boolean, next?: BlockViewConfig) {
    // Avoid following an incoming saved tab between closing and applying a draft.
    batch(() => {
      if (next) props.onConfig?.(next);
      setEditing(start ? props.config : undefined);
      props.onEditingRules?.(start);
    });
  }
  const numbers = createMemo(() =>
    !active()
      ? []
      : Array.from(
          new Set(
            props.rows.flatMap((row) =>
              Object.entries(row.fieldTypes ?? {})
                .filter(([, type]) => type === 'number')
                .map(([name]) => name)
            )
          )
        )
  );
  const dates = createMemo(
    () =>
      new Set(
        active()
          ? props.rows.flatMap((row) =>
              Object.entries(row.fieldTypes ?? {})
                .filter(([, type]) => type === 'date')
                .map(([name]) => name)
            )
          : []
      )
  );
  const formulas = createMemo(
    () => props.config.rules?.formulas.map((f) => f.name) ?? []
  );
  const [expanded, setExpanded] = createSignal<{
    config: BlockViewConfig;
    limit: number;
  }>();
  const limit = () => {
    const current = expanded();
    return current?.config === props.config ? current.limit : PAGE_SIZE;
  };
  function showMore(event: MouseEvent) {
    const start = limit();
    setExpanded({ config: props.config, limit: start + PAGE_SIZE });
    // When the final page removes the button, keyboard focus should land on
    // the first new result, including when this crosses a group boundary.
    if (event.detail === 0 && limit() >= projection().visible.length)
      queueMicrotask(() => {
        const opened =
          section.querySelectorAll<HTMLButtonElement>('[data-view-source]');
        opened[start]?.focus();
      });
  }

  const projection = createMemo(() =>
    projectBlocks(props.rows, props.config, formatLocale())
  );
  // Group and order the full result before limiting the rendered rows.
  // A single page budget is shared by every group in its display order.
  const page = createMemo(() => {
    let remaining = limit();
    const groups = new Map<string, BlockViewRow[]>();
    for (const [group, rows] of projection().groups) {
      groups.set(
        group,
        rows.length <= remaining ? rows : rows.slice(0, remaining)
      );
      remaining -= rows.length;
      if (remaining <= 0) break;
    }
    return groups;
  });
  const dateNames = createMemo(() => fieldsOfType(props.rows, 'date'));
  const numberNames = createMemo(() => fieldsOfType(props.rows, 'number'));
  // A column of a value worked out from other blocks cannot take a card.
  const derivedGroup = createMemo(() => {
    const name = kanbanField(props.config.group);
    return (
      name !== undefined && props.rows.some((r) => r.derived?.includes(name))
    );
  });
  const placeNames = createMemo(() => fieldsOfType(props.rows, 'location'));
  const placed = createMemo(() =>
    props.config.layout === 'map'
      ? placedRows(
          projection().visible,
          viewPlaceField(props.config, placeNames())
        )
      : []
  );
  const fields = createMemo(() =>
    Array.from(new Set(props.rows.flatMap((row) => Object.keys(row.fields))))
  );
  const tags = createMemo(() =>
    Array.from(new Set(props.rows.flatMap((row) => row.tags)))
  );
  const [fieldPage, setFieldPage] = createSignal(0);
  const fieldStart = () =>
    Math.min(
      fieldPage(),
      Math.floor(Math.max(0, fields().length - 1) / FIELD_PAGE_SIZE)
    ) * FIELD_PAGE_SIZE;
  const visibleFields = createMemo(() =>
    fields().slice(fieldStart(), fieldStart() + FIELD_PAGE_SIZE)
  );
  let previousFields: HTMLButtonElement | undefined;
  let nextFields: HTMLButtonElement | undefined;

  function restoreFieldFocus(from: HTMLButtonElement) {
    const document = from.ownerDocument;
    queueMicrotask(() => {
      if (
        !section.isConnected ||
        section.closest('[inert]') ||
        !document.hasFocus() ||
        (document.activeElement !== from &&
          document.activeElement !== document.body) ||
        (from.isConnected && !from.disabled)
      )
        return;
      const target =
        [previousFields, nextFields].find(
          (button) => button?.isConnected && !button.disabled
        ) ??
        section.querySelector<HTMLButtonElement>('[data-view-source]') ??
        section.querySelector<HTMLButtonElement>('button:not([disabled])');
      target?.focus({ preventScroll: true });
    });
  }

  function changeFieldPage(page: number, from: HTMLButtonElement) {
    const ownedFocus = from.ownerDocument.activeElement === from;
    setFieldPage(page);
    const atBoundary =
      from === previousFields
        ? fieldStart() === 0
        : fieldStart() + FIELD_PAGE_SIZE >= fields().length;
    if (ownedFocus && atBoundary) restoreFieldFocus(from);
  }

  return (
    <section
      ref={section}
      aria-label={t('markdownEditor.viewLayout')}
      class="ph-no-capture flex min-h-0 min-w-0 grow flex-col bg-surface text-ink"
    >
      <Show
        when={!active()}
        fallback={
          <BlockRuleEditor
            rows={props.rows}
            fields={fields()}
            numbers={numbers()}
            dates={dates()}
            original={props.config}
            onClose={() => editRules(false)}
            onApply={(next) => editRules(false, next)}
          />
        }
      >
        <Show when={props.onConfig}>
          {(change) => (
            <Toolbar
              onRules={() => editRules(true)}
              config={props.config}
              onConfig={change()}
              fields={fields()}
              dates={dateNames()}
              numbers={numberNames()}
              places={placeNames()}
              tags={tags()}
            />
          )}
        </Show>
        <Show
          when={
            props.config.layout === 'table' && fields().length > FIELD_PAGE_SIZE
          }
        >
          {(_visible) => {
            // Capture ownership before removing a pager after remote fields
            // shrink. A reader focused elsewhere keeps their current focus.
            onCleanup(() => {
              const focused = [previousFields, nextFields].find(
                (button) => button === section.ownerDocument.activeElement
              );
              if (focused) restoreFieldFocus(focused);
            });
            return (
              <div class="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-edge-muted px-3 py-2 text-xs">
                <Button
                  ref={previousFields}
                  size="sm"
                  variant="ghost"
                  disabled={fieldStart() === 0}
                  onClick={(
                    event: MouseEvent & { currentTarget: HTMLButtonElement }
                  ) =>
                    changeFieldPage(
                      fieldStart() / FIELD_PAGE_SIZE - 1,
                      event.currentTarget
                    )
                  }
                >
                  {t('markdownEditor.viewPreviousFields')}
                </Button>
                <span role="status" class="tabular-nums">
                  {t('markdownEditor.viewFieldPage', {
                    start: fieldStart() + 1,
                    end: Math.min(
                      fieldStart() + FIELD_PAGE_SIZE,
                      fields().length
                    ),
                    total: fields().length,
                  })}
                </span>
                <Button
                  ref={nextFields}
                  size="sm"
                  variant="ghost"
                  disabled={fieldStart() + FIELD_PAGE_SIZE >= fields().length}
                  onClick={(
                    event: MouseEvent & { currentTarget: HTMLButtonElement }
                  ) =>
                    changeFieldPage(
                      fieldStart() / FIELD_PAGE_SIZE + 1,
                      event.currentTarget
                    )
                  }
                >
                  {t('markdownEditor.viewNextFields')}
                </Button>
              </div>
            );
          }}
        </Show>
        <Switch>
          <Match when={!projection().visible.length}>
            <div
              role="status"
              class="flex grow flex-col items-center justify-center gap-3 p-4 text-sm text-ink-muted"
            >
              {t('markdownEditor.viewNoMatches')}
              <Show
                when={
                  props.onConfig &&
                  (props.config.tag ||
                    props.config.query ||
                    props.config.rules?.conditions.length)
                }
              >
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() =>
                    props.onConfig?.({
                      ...props.config,
                      tag: '',
                      query: '',
                      rules: props.config.rules?.formulas.length
                        ? { ...props.config.rules, conditions: [] }
                        : undefined,
                    })
                  }
                >
                  {t('markdownEditor.viewReset')}
                </Button>
              </Show>
            </div>
          </Match>
          <Match when={props.config.layout === 'board'}>
            <BlockWhiteboard
              rows={props.rows}
              visible={projection().visible}
              onOpen={props.onOpen}
              onEdit={props.onEdit}
              onMove={props.onMove}
              board={props.board}
            />
          </Match>
          <Match when={props.config.layout === 'outline'}>
            <BlockOutlineList
              rows={projection().visible}
              onOpen={props.onOpen}
              onEdit={props.onEdit}
            />
          </Match>
          <Match when={props.config.layout === 'lanes'}>
            <BlockLanes
              all={props.rows}
              rows={projection().visible}
              onOpen={props.onOpen}
              onEdit={props.onEdit}
            />
          </Match>
          <Match when={props.config.layout === 'mindmap'}>
            <BlockMindMap
              all={props.rows}
              rows={projection().visible}
              onOpen={props.onOpen}
              onEdit={props.onEdit}
              outline={props.outline}
            />
          </Match>
          <Match when={props.config.layout === 'graph'}>
            <BlockGraph rows={projection().visible} onOpen={props.onOpen} />
          </Match>
          <Match when={props.config.layout === 'pivot'}>
            <BlockPivot
              rows={projection().visible}
              rowBy={props.config.group}
              columnBy={props.config.columns ?? ''}
              measure={props.config.measure}
            />
          </Match>
          <Match when={props.config.layout === 'map'}>
            <Show
              when={viewPlaceField(props.config, placeNames())}
              fallback={
                <p
                  role="status"
                  class="flex grow items-center justify-center p-4 text-sm text-ink-muted"
                >
                  {t('markdownEditor.viewNoPlaceFields')}
                </p>
              }
            >
              <p class="shrink-0 border-b border-edge-muted px-3 py-2 text-xs text-ink-muted">
                {t('markdownEditor.viewUnplaced', {
                  count: projection().visible.length - placed().length,
                })}
              </p>
              <Suspense>
                <BlockMap
                  points={placed()}
                  onOpen={props.onOpen}
                  onEdit={props.onEdit}
                />
              </Suspense>
            </Show>
          </Match>
          <Match when={props.config.layout === 'kanban'}>
            <BlockKanban
              group={props.config.group}
              groups={projection().groups}
              onOpen={props.onOpen}
              onEdit={props.onEdit}
              onField={derivedGroup() ? undefined : props.onField}
            />
          </Match>
          <Match when={props.config.layout === 'calendar'}>
            <BlockCalendar
              rows={projection().visible}
              field={viewDateField(props.config, dateNames())}
              onOpen={props.onOpen}
              onEdit={props.onEdit}
              onField={props.onField}
            />
          </Match>
          <Match when={props.config.layout === 'timeline'}>
            <BlockTimeline
              rows={projection().visible}
              field={viewDateField(props.config, dateNames())}
              end={props.config.end}
              onOpen={props.onOpen}
              onEdit={props.onEdit}
            />
          </Match>
          <Match when={true}>
            <BlockScroll orientation="both">
              <For each={Array.from(page().keys())}>
                {(group) => (
                  <div>
                    <Show when={props.config.group}>
                      <h3 class="flex items-center gap-2 border-y border-edge-muted bg-inset px-4 py-2 text-sm font-medium wrap-anywhere">
                        {group || t('markdownEditor.viewNoValue')}
                        <span class="text-xs text-ink-muted tabular-nums">
                          {projection()
                            .groups.get(group)
                            ?.length.toLocaleString(formatLocale())}
                        </span>
                      </h3>
                    </Show>
                    <Show
                      when={props.config.layout === 'table'}
                      fallback={
                        <div class="grid grid-cols-[repeat(auto-fill,minmax(min(100%,15rem),1fr))] gap-3 p-4">
                          <Key each={page().get(group)} by="key">
                            {(row) => (
                              <BlockCard
                                row={row()}
                                onOpen={props.onOpen}
                                onEdit={props.onEdit}
                              />
                            )}
                          </Key>
                        </div>
                      }
                    >
                      <BlockTable
                        rows={page().get(group) ?? []}
                        formulas={formulas()}
                        fields={visibleFields()}
                        onOpen={props.onOpen}
                        onEdit={props.onEdit}
                      />
                    </Show>
                  </div>
                )}
              </For>
              <Show when={limit() < projection().visible.length}>
                <div class="flex items-center justify-center gap-2 p-3">
                  <Button variant="secondary" size="sm" onClick={showMore}>
                    {t('common.showMore')}
                  </Button>
                  <span class="text-xs text-ink-muted tabular-nums">
                    {limit().toLocaleString(formatLocale())} /{' '}
                    {projection().visible.length.toLocaleString(formatLocale())}
                  </span>
                </div>
              </Show>
            </BlockScroll>
          </Match>
        </Switch>
      </Show>
    </section>
  );
}

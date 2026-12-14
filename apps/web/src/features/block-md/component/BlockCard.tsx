import { formatLocale, t } from '@app/lib/i18n';
import Pencil from '@icon/system/regular/pencil.svg';
import { Button, Card, TagDot } from '@ui';
import { For, type JSX, Show } from 'solid-js';
import { BlockReferenceButton } from './BlockReferences';
import type { OutlineBlock } from './block-outline';
import type { BlockViewRow } from './block-views';

export function displayField(row: BlockViewRow, name: string) {
  if (!Object.hasOwn(row.fields, name)) return '';
  const value = row.fields[name];
  if (!value) return '';
  const type = row.fieldTypes?.[name];
  if (type === 'checkbox')
    return value === 'true'
      ? t('markdownEditor.viewYes')
      : t('markdownEditor.viewNo');
  if (type === 'number' && Number.isFinite(Number(value))) {
    return Number(value).toLocaleString(formatLocale(), {
      maximumSignificantDigits: 17,
    });
  }
  if (type === 'date') {
    const date = new Date(value);
    if (Number.isFinite(date.valueOf()))
      return date.toLocaleDateString(formatLocale(), { timeZone: 'UTC' });
  }
  return value;
}

type BlockActionProps = {
  row: BlockViewRow;
  onOpen: (row: BlockViewRow) => void;
  onEdit?: (row: BlockViewRow) => void;
};

export function OpenBlock(props: Pick<BlockActionProps, 'row' | 'onOpen'>) {
  const label = () => props.row.text || t('markdownEditor.emptyBlock');
  return (
    <Button
      variant="row"
      data-view-source=""
      fullWidth
      appearance="bare"
      aria-label={label()}
      onClick={() => props.onOpen(props.row)}
    >
      <span
        dir="auto"
        class="line-clamp-3 w-full text-start font-normal whitespace-normal wrap-anywhere"
        classList={{ 'font-semibold': props.row.heading }}
      >
        {label()}
      </span>
    </Button>
  );
}

export function EditBlock(props: Pick<BlockActionProps, 'row' | 'onEdit'>) {
  return (
    <Show when={props.onEdit && props.row.id}>
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label={t('markdownEditor.viewEdit')}
        tooltip={t('markdownEditor.viewEdit')}
        onClick={() => props.onEdit?.(props.row)}
      >
        <Pencil class="size-4 touch:size-5" />
      </Button>
    </Show>
  );
}

const TAG_COLORS = [
  'var(--color-accent)',
  'var(--color-violet)',
  'var(--color-green)',
  'var(--color-amber)',
];

export function BlockTags(props: { tags: readonly string[] }) {
  return (
    <For each={props.tags}>
      {(tag) => (
        <span class="inline-flex max-w-full min-w-0 items-center gap-1.5 rounded-md bg-inset px-2 py-0.5 text-xs font-medium text-ink-muted">
          <TagDot
            size="sm"
            fill={TAG_COLORS[tag.charCodeAt(0) % TAG_COLORS.length]}
          />
          <span dir="auto" class="truncate">
            {tag}
          </span>
        </span>
      )}
    </For>
  );
}

export function BlockCard(
  props: BlockActionProps & {
    handle?: JSX.Element;
    onLocate?: (row: OutlineBlock) => boolean;
    scrollDetails?: boolean;
  }
) {
  return (
    <Card
      variant="filled"
      class="h-full gap-1 overflow-hidden p-2 not-touch:hover:border-edge-focus"
    >
      <div class="flex shrink-0 items-center gap-1">
        {props.handle}
        <div class="flex min-w-0 grow items-center gap-1 overflow-hidden">
          <BlockTags tags={props.row.tags} />
        </div>
        <BlockReferenceButton row={props.row} onLocate={props.onLocate} />
        <EditBlock row={props.row} onEdit={props.onEdit} />
      </div>
      <OpenBlock row={props.row} onOpen={props.onOpen} />
      <Show
        when={
          Object.keys(props.row.fields).length ||
          Object.keys(props.row.calculations ?? {}).length
        }
      >
        <div
          class="mt-auto min-h-0 overflow-y-auto overscroll-contain px-2 pb-1 text-xs"
          role={props.scrollDetails ? 'region' : undefined}
          tabIndex={props.scrollDetails ? 0 : undefined}
          aria-label={
            props.scrollDetails ? t('markdownEditor.wsDetails') : undefined
          }
        >
          <dl class="flex flex-col gap-1">
            <For each={Object.entries(props.row.calculations ?? {})}>
              {([name, value]) => (
                <div class="flex min-w-0 shrink-0 gap-2">
                  <dt class="shrink-0 max-w-2/5 truncate text-ink-muted">
                    ƒ {name}
                  </dt>
                  <dd dir="auto" class="truncate">
                    {value == null
                      ? '—'
                      : value.toLocaleString(formatLocale(), {
                          maximumSignificantDigits: 15,
                        })}
                  </dd>
                </div>
              )}
            </For>
            <For each={Object.keys(props.row.fields)}>
              {(name) => (
                <div class="flex min-w-0 shrink-0 gap-2">
                  <dt class="shrink-0 max-w-2/5 truncate text-ink-muted">
                    {name}
                  </dt>
                  <dd dir="auto" class="truncate">
                    {displayField(props.row, name)}
                  </dd>
                </div>
              )}
            </For>
          </dl>
        </div>
      </Show>
    </Card>
  );
}

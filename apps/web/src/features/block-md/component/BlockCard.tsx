import { formatLocale, t } from '@app/lib/i18n';
import { isMobile } from '@core/mobile/isMobile';
import Info from '@icon/system/regular/info.svg';
import Pencil from '@icon/system/regular/pencil.svg';
import { Button, Card, Dialog, Panel, TagDot } from '@ui';
import { createSignal, For, type JSX, Show } from 'solid-js';
import { BlockReferenceButton } from './BlockReferences';
import type { OutlineBlock } from './block-outline';
import type { BlockViewRow } from './block-views';

/** Making a formatter costs far more than using one, and a view of cards formats
 * hundreds of values. */
const formatters = new Map<
  string,
  { number: Intl.NumberFormat; date: Intl.DateTimeFormat }
>();
function fieldFormat() {
  const locale = formatLocale();
  let format = formatters.get(locale);
  if (!format) {
    format = {
      number: new Intl.NumberFormat(locale, { maximumSignificantDigits: 17 }),
      date: new Intl.DateTimeFormat(locale, { timeZone: 'UTC' }),
    };
    formatters.set(locale, format);
  }
  return format;
}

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
    return fieldFormat().number.format(Number(value));
  }
  if (type === 'date') {
    const date = new Date(value);
    if (Number.isFinite(date.valueOf())) return fieldFormat().date.format(date);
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
  const [details, setDetails] = createSignal(false);
  let detailsButton: HTMLButtonElement | undefined;
  return (
    <>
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
          <Button
            ref={detailsButton}
            variant="ghost"
            size="icon-sm"
            aria-label={t('markdownEditor.wsDetails')}
            tooltip={t('markdownEditor.wsDetails')}
            onClick={() => setDetails(true)}
          >
            <Info class="size-4 touch:size-5" />
          </Button>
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
      <Dialog
        open={details()}
        onOpenChange={setDetails}
        position="center"
        class={isMobile() ? undefined : 'w-[min(40rem,90vw)]'}
        layout={isMobile() ? undefined : 'flex'}
        onCloseAutoFocus={(event) => {
          if (detailsButton?.isConnected) {
            event.preventDefault();
            detailsButton.focus({ preventScroll: true });
          }
        }}
      >
        <Panel
          depth={2}
          class={isMobile() ? 'ph-no-capture' : 'ph-no-capture max-h-[85dvh]'}
        >
          <Panel.Header class="px-4">
            <Dialog.Title>{t('markdownEditor.wsDetails')}</Dialog.Title>
          </Panel.Header>
          <Panel.Body scroll={!isMobile()} class="space-y-4 p-4 text-sm">
            <p dir="auto" class="whitespace-pre-wrap wrap-anywhere">
              {props.row.searchText ?? props.row.text}
            </p>
            <Show when={props.row.tags.length}>
              <p dir="auto" class="wrap-anywhere">
                {props.row.tags.join(', ')}
              </p>
            </Show>
            <dl class="space-y-3">
              <For each={Object.entries(props.row.calculations ?? {})}>
                {([name, value]) => (
                  <div>
                    <dt dir="auto" class="font-medium wrap-anywhere">
                      ƒ {name}
                    </dt>
                    <dd dir="auto" class="whitespace-pre-wrap wrap-anywhere">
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
                  <div>
                    <dt dir="auto" class="font-medium wrap-anywhere">
                      {name}
                    </dt>
                    <dd dir="auto" class="whitespace-pre-wrap wrap-anywhere">
                      {displayField(props.row, name)}
                    </dd>
                  </div>
                )}
              </For>
            </dl>
          </Panel.Body>
          <Dialog.Footer class="justify-end px-4 py-3">
            <Button variant="secondary" onClick={() => setDetails(false)}>
              {t('common.close')}
            </Button>
          </Dialog.Footer>
        </Panel>
      </Dialog>
    </>
  );
}

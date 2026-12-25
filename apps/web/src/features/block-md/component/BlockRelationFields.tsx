import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { lazyNamed } from '@core/util/lazyNamed';
import type { DocumentObjectKind } from '@service-storage/client';
import { Button, Input } from '@ui';
import {
  createMemo,
  createSignal,
  For,
  onCleanup,
  Show,
  Suspense,
} from 'solid-js';
import { registerBlockObject } from './block-object-commands';
import type { OutlineBlock } from './block-outline';
import { createBlockNames } from './block-related';
import {
  ROLLUP_OPS,
  type Rollup,
  type RollupOp,
  readRollup,
  relatedIds,
} from './block-rollups';

const SyncedBlockPicker = lazyNamed(
  () =>
    import(
      '@core/component/LexicalMarkdown/component/decorator/SyncedBlockPicker'
    ),
  'SyncedBlockPicker'
);

/** The document whose blocks a property editor can relate. */
export type RelationSource = {
  documentId: string;
  outline: () => readonly OutlineBlock[];
  /** The id and kind a block registers as an object with. */
  target: (
    row: OutlineBlock
  ) => { nodeId: string; kind: DocumentObjectKind } | undefined;
};

/** Registers a block so that others can name it; undefined when it cannot. */
export async function blockObjectId(source: RelationSource, row: OutlineBlock) {
  const target = source.target(row);
  if (!target) return;
  const result = await registerBlockObject(source.documentId, target).catch(
    () => undefined
  );
  return result?.isOk() ? result.value.objectId : undefined;
}

/** The blocks a relation names, with a way to add and remove them. */
export function RelationField(props: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  source: RelationSource;
}) {
  const ids = () => relatedIds(props.value);
  const name = createBlockNames({
    documentId: props.source.documentId,
    outline: props.source.outline,
    ids,
  });
  const [picking, setPicking] = createSignal<'here' | 'elsewhere'>();
  function add(id: string) {
    props.onChange(relatedIds(`${props.value} ${id}`).join(' '));
    setPicking(undefined);
  }
  return (
    <div role="group" aria-label={props.label} class="flex flex-col gap-1">
      <ul class="flex flex-col">
        <For each={ids()}>
          {(id) => (
            <li class="flex items-center gap-1">
              <span dir="auto" class="min-w-0 grow truncate">
                {name(id)}
              </span>
              <Button
                size="sm"
                variant="ghost"
                aria-label={t('markdownEditor.relationRemove', {
                  name: name(id),
                })}
                onClick={() =>
                  props.onChange(
                    ids()
                      .filter((other) => other !== id)
                      .join(' ')
                  )
                }
              >
                {t('markdownEditor.wsRemove')}
              </Button>
            </li>
          )}
        </For>
      </ul>
      <Show
        when={picking()}
        fallback={
          <Button
            size="sm"
            variant="ghost"
            class="self-start"
            onClick={() => setPicking('here')}
          >
            + {t('markdownEditor.relationAdd')}
          </Button>
        }
      >
        <div class="flex flex-col gap-1 rounded-md border border-edge-muted p-2">
          <Show
            when={picking() === 'here'}
            fallback={
              <Suspense>
                <SyncedBlockPicker
                  hostDocumentId={props.source.documentId}
                  onPick={add}
                />
              </Suspense>
            }
          >
            <LocalBlocks source={props.source} onPick={add} />
          </Show>
          <div class="flex flex-wrap gap-1">
            <Button
              size="sm"
              variant="ghost"
              onClick={() =>
                setPicking((from) => (from === 'here' ? 'elsewhere' : 'here'))
              }
            >
              {picking() === 'here'
                ? t('markdownEditor.relationElsewhere')
                : t('markdownEditor.relationHere')}
            </Button>
            <Button
              size="sm"
              variant="ghost"
              onClick={() => setPicking(undefined)}
            >
              {t('common.cancel')}
            </Button>
          </div>
        </div>
      </Show>
    </div>
  );
}

const SHOWN_BLOCKS = 8;

function LocalBlocks(props: {
  source: RelationSource;
  onPick: (objectId: string) => void;
}) {
  const [query, setQuery] = createSignal('');
  const [failed, setFailed] = createSignal(false);
  let open = true;
  onCleanup(() => {
    open = false;
  });
  const matches = createMemo(() => {
    const words = query().trim().toLocaleLowerCase();
    return props.source
      .outline()
      .filter((row) => row.id && row.text.toLocaleLowerCase().includes(words))
      .slice(0, SHOWN_BLOCKS);
  });
  async function pick(row: OutlineBlock) {
    setFailed(false);
    const id = await blockObjectId(props.source, row);
    if (!open) return;
    if (id) props.onPick(id);
    else setFailed(true);
  }
  return (
    <>
      <Input
        size="sm"
        type="search"
        aria-label={t('syncedBlock.searchBlocks')}
        placeholder={t('syncedBlock.searchBlocks')}
        value={query()}
        onInput={(event) => setQuery(event.currentTarget.value)}
      />
      <Show when={failed()}>
        <p role="alert" class="text-xs text-failure-ink">
          {t('markdownEditor.relationFailed')}
        </p>
      </Show>
      <ul class="flex flex-col">
        <For
          each={matches()}
          fallback={
            <li class="px-2 py-1 text-ink-muted">
              {t('syncedBlock.noBlocks')}
            </li>
          }
        >
          {(row) => (
            <li>
              <Button
                size="sm"
                variant="row"
                fullWidth
                onClick={() => fireAndForget(pick(row), 'block-relation-pick')}
              >
                <span dir="auto" class="truncate">
                  {row.text || t('markdownEditor.emptyBlock')}
                </span>
              </Button>
            </li>
          )}
        </For>
      </ul>
    </>
  );
}

const OP_LABELS: Record<RollupOp, () => string> = {
  sum: () => t('markdownEditor.rollupSum'),
  count: () => t('markdownEditor.rollupCount'),
  average: () => t('markdownEditor.rollupAverage'),
  min: () => t('markdownEditor.rollupMin'),
  max: () => t('markdownEditor.rollupMax'),
};

/** What a rollup combines, over which relation. */
export function RollupField(props: {
  value: string;
  onChange: (value: string) => void;
}) {
  const rollup = (): Rollup =>
    readRollup(props.value) ?? {
      of: '',
      relation: '',
      property: '',
      op: 'sum',
    };
  const change = (next: Partial<Rollup>) =>
    props.onChange(JSON.stringify({ ...rollup(), ...next }));
  return (
    <div class="flex flex-col gap-1">
      <div class="flex flex-wrap items-center gap-1">
        <select
          class="rounded border border-edge-muted bg-surface p-1 text-sm"
          aria-label={t('markdownEditor.rollupOp')}
          value={rollup().op}
          onChange={(event) => {
            const op = ROLLUP_OPS.find(
              (id) => id === event.currentTarget.value
            );
            if (op) change({ op });
          }}
        >
          <For each={ROLLUP_OPS}>
            {(op) => <option value={op}>{OP_LABELS[op]()}</option>}
          </For>
        </select>
        <Show when={rollup().op !== 'count'}>
          <div class="min-w-24 flex-1">
            <Input
              aria-label={t('markdownEditor.rollupProperty')}
              placeholder={t('markdownEditor.rollupProperty')}
              value={rollup().property}
              maxLength={80}
              onInput={(event) =>
                change({ property: event.currentTarget.value })
              }
            />
          </div>
        </Show>
        <div class="min-w-24 flex-1">
          <Input
            aria-label={t('markdownEditor.rollupRelation')}
            placeholder={t('markdownEditor.rollupRelation')}
            value={rollup().relation}
            maxLength={80}
            onInput={(event) => change({ relation: event.currentTarget.value })}
          />
        </div>
      </div>
      <p class="text-xs text-ink-muted">{t('markdownEditor.rollupHint')}</p>
    </div>
  );
}

import { formatLocale, t } from '@app/lib/i18n';
import { isMobile } from '@core/mobile/isMobile';
import Arrow from '@icon/system/regular/arrow-bend-down-right.svg';
import Graph from '@icon/system/regular/graph.svg';
import Unlink from '@icon/system/regular/link-break.svg';
import Plus from '@icon/system/regular/plus.svg';
import Close from '@icon/system/regular/x.svg';
import { Key } from '@solid-primitives/keyed';
import { Button, Dialog, Input, Panel } from '@ui';
import type { LexicalEditor } from 'lexical';
import {
  createContext,
  createMemo,
  createSignal,
  For,
  type ParentProps,
  Show,
  useContext,
} from 'solid-js';
import { editBlockData } from './block-data';
import type { OutlineBlock } from './block-outline';
import {
  $readBlockReferences,
  type BlockEdge,
  type ReferenceChange,
  type ReferenceGraph,
} from './block-references';

type Locate = (row: OutlineBlock) => boolean;

export const BlockReferenceContext = createContext<{
  graph: () => ReferenceGraph;
  edges: () => readonly BlockEdge[];
  canEdit: () => boolean;
  show: (row: OutlineBlock, onLocate?: Locate) => void;
}>();

export function useBlockReferences() {
  return useContext(BlockReferenceContext);
}

export function BlockReferences(
  props: ParentProps<{
    editor: LexicalEditor;
    rows: readonly OutlineBlock[];
    allowLinks: boolean;
    canEdit: boolean;
    onOpen: (row: OutlineBlock) => void;
  }>
) {
  const [active, setActive] = createSignal<{
    row: OutlineBlock;
    onLocate?: Locate;
  }>();
  const graph = createMemo(() =>
    props.editor.getEditorState().read(() => $readBlockReferences(props.rows))
  );
  const canEdit = () =>
    props.canEdit && props.allowLinks && props.editor.isEditable();
  const context = {
    graph,
    edges: () => graph().edges,
    canEdit,
    show: (row: OutlineBlock, onLocate?: Locate) =>
      setActive({ row, onLocate }),
  };
  return (
    <BlockReferenceContext.Provider value={context}>
      {props.children}
      <Show when={active()} keyed>
        {(entry) => (
          <ReferenceDialog
            row={entry.row}
            graph={graph()}
            canEdit={canEdit()}
            onChange={(change) => editBlockData(props.editor, canEdit, change)}
            onClose={() => setActive(undefined)}
            onOpen={(row) => {
              setActive(undefined);
              if (!entry.onLocate?.(row)) props.onOpen(row);
            }}
          />
        )}
      </Show>
    </BlockReferenceContext.Provider>
  );
}

export function BlockReferenceButton(props: {
  row: OutlineBlock;
  onLocate?: Locate;
  linkedOnly?: boolean;
}) {
  const refs = useBlockReferences();
  if (!refs) return;
  const linked = () => {
    const id = props.row.id;
    return (
      id && (refs.graph().incoming.has(id) || refs.graph().outgoing.has(id))
    );
  };
  return (
    <Show
      when={
        props.row.id &&
        refs.graph().byId.get(props.row.id)?.key === props.row.key &&
        (linked() || (!props.linkedOnly && refs.canEdit()))
      }
    >
      <Button
        size="icon-sm"
        variant={linked() ? 'secondary' : 'ghost'}
        aria-label={t('markdownEditor.refTitle')}
        tooltip={t('markdownEditor.refTitle')}
        onClick={() => refs.show(props.row, props.onLocate)}
      >
        <Graph class="size-4 touch:size-5" />
      </Button>
    </Show>
  );
}

export function BlockReferenceExcerpts(props: {
  row: OutlineBlock;
  onOpen: (row: OutlineBlock) => void;
}) {
  const refs = useBlockReferences();
  if (!refs) return;
  const links = () =>
    props.row.id ? refs.graph().outgoing.get(props.row.id) : undefined;
  return (
    <Show when={links()}>
      {(targets) => (
        <div class="ms-9 flex min-w-0 flex-col gap-1 border-s border-edge ps-2 text-ink-muted">
          <For each={targets().slice(0, 3)}>
            {(target) => {
              const row = () => refs.graph().byId.get(target);
              return (
                <Button
                  variant="row"
                  size="sm"
                  class="min-w-0 justify-start text-start"
                  onClick={() => {
                    const block = row();
                    if (block) props.onOpen(block);
                    else refs.show(props.row);
                  }}
                >
                  <Arrow class="size-4 shrink-0" />
                  <span dir="auto" class="truncate">
                    {row()
                      ? row()?.text || t('markdownEditor.emptyBlock')
                      : t('markdownEditor.refUnavailable')}
                  </span>
                </Button>
              );
            }}
          </For>
          <Show when={targets().length > 3}>
            <Button
              size="sm"
              variant="ghost"
              onClick={() => refs.show(props.row)}
            >
              {t('common.showMore')}
            </Button>
          </Show>
        </div>
      )}
    </Show>
  );
}

const PAGE_SIZE = 30;

function ReferenceDialog(props: {
  row: OutlineBlock;
  graph: ReferenceGraph;
  canEdit: boolean;
  onChange: (change: ReferenceChange) => boolean;
  onClose: () => void;
  onOpen: (row: OutlineBlock) => void;
}) {
  const [query, setQuery] = createSignal('');
  const [limit, setLimit] = createSignal(PAGE_SIZE);
  const [failed, setFailed] = createSignal(false);
  const id = props.row.id ?? '';
  const source = () => {
    const row = props.graph.byId.get(id);
    if (row?.key === props.row.key) return row;
  };
  const options = createMemo(() => {
    if (!props.canEdit || !source()) return [];
    const locale = formatLocale();
    const words = query()
      .toLocaleLowerCase(locale)
      .split(/\s+/)
      .filter(Boolean);
    const linked = new Set(props.graph.outgoing.get(id));
    const matches: OutlineBlock[] = [];
    for (const [key, row] of props.graph.byId) {
      if (key === id || linked.has(key)) continue;
      if (words.length) {
        const text = (row.searchText ?? row.text).toLocaleLowerCase(locale);
        if (!words.every((word) => text.includes(word))) continue;
      }
      matches.push(row);
      if (matches.length > limit()) break;
    }
    return matches;
  });
  function change(value: ReferenceChange) {
    const ok = props.onChange(value);
    setFailed(!ok);
    if (ok && value.kind === 'link') {
      setQuery('');
      setLimit(PAGE_SIZE);
    }
  }
  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) props.onClose();
      }}
      class={isMobile() ? undefined : 'w-[min(32rem,94vw)]'}
    >
      <Panel
        depth={2}
        class="ph-no-capture rounded-xl text-sm"
        classList={{ 'max-h-[80dvh]': !isMobile() }}
      >
        <Panel.Header class="gap-2 px-4">
          <Dialog.Title class="grow font-medium">
            {t('markdownEditor.refTitle')}
          </Dialog.Title>
          <Button
            size="icon-sm"
            variant="ghost"
            aria-label={t('common.close')}
            onClick={props.onClose}
          >
            <Close />
          </Button>
        </Panel.Header>
        <Panel.Body scroll={!isMobile()}>
          <div class="flex flex-col gap-4 p-4">
            <Show
              when={source()}
              fallback={<p role="status">{t('markdownEditor.blockGone')}</p>}
            >
              {(current) => (
                <>
                  <Dialog.Description class="wrap-anywhere font-medium">
                    {current().text || t('markdownEditor.emptyBlock')}
                  </Dialog.Description>
                  <Show when={failed()}>
                    <p role="alert" class="text-failure-ink">
                      {t('markdownEditor.wsChanged')}
                    </p>
                  </Show>
                  <For each={['outgoing', 'incoming'] as const}>
                    {(direction) => (
                      <Show when={props.graph[direction].get(id)}>
                        {(links) => (
                          <section class="flex flex-col gap-1">
                            <h3 class="text-xs font-medium text-ink-muted">
                              {direction === 'outgoing'
                                ? t('markdownEditor.refOutgoing')
                                : t('markdownEditor.refIncoming')}
                            </h3>
                            <For each={links()}>
                              {(other) => (
                                <div class="flex items-center gap-1">
                                  <Show
                                    when={props.graph.byId.get(other)}
                                    fallback={
                                      <span class="grow text-ink-muted">
                                        {t('markdownEditor.refUnavailable')}
                                      </span>
                                    }
                                  >
                                    {(row) => (
                                      <Button
                                        variant="row"
                                        size="md"
                                        class="min-w-0 grow justify-start text-start"
                                        onClick={() => props.onOpen(row())}
                                      >
                                        <span class="text-xs tabular-nums text-ink-muted">
                                          {props.graph.order
                                            .get(other)
                                            ?.toLocaleString(formatLocale())}
                                        </span>
                                        <span class="truncate" dir="auto">
                                          {row().text ||
                                            t('markdownEditor.emptyBlock')}
                                        </span>
                                      </Button>
                                    )}
                                  </Show>
                                  <Show when={props.canEdit}>
                                    <Button
                                      size="icon-sm"
                                      variant="ghost"
                                      aria-label={t('markdownEditor.refRemove')}
                                      tooltip={t('markdownEditor.refRemove')}
                                      onClick={() =>
                                        change({
                                          kind: 'unlink',
                                          row: current(),
                                          edge:
                                            direction === 'outgoing'
                                              ? { source: id, target: other }
                                              : { source: other, target: id },
                                        })
                                      }
                                    >
                                      <Unlink class="size-4 touch:size-5" />
                                    </Button>
                                  </Show>
                                </div>
                              )}
                            </For>
                          </section>
                        )}
                      </Show>
                    )}
                  </For>
                  <Show when={props.canEdit}>
                    <section class="flex flex-col gap-2">
                      <h3 class="font-medium">{t('markdownEditor.refAdd')}</h3>
                      <p class="text-xs text-ink-muted">
                        {t('markdownEditor.refHint')}
                      </p>
                      <Input
                        size="sm"
                        type="search"
                        aria-label={t('markdownEditor.refSearch')}
                        placeholder={t('markdownEditor.refSearch')}
                        value={query()}
                        onInput={(event) => {
                          setQuery(event.currentTarget.value);
                          setLimit(PAGE_SIZE);
                        }}
                      />
                      <Key
                        each={options().slice(0, limit())}
                        by="key"
                        fallback={
                          <p class="text-xs text-ink-muted">
                            {t('markdownEditor.viewNoMatches')}
                          </p>
                        }
                      >
                        {(row) => (
                          <Button
                            variant="row"
                            size="md"
                            class="min-w-0 justify-start text-start"
                            onClick={() =>
                              change({
                                kind: 'link',
                                row: current(),
                                target: row(),
                              })
                            }
                          >
                            <Plus class="size-4 shrink-0" />
                            <span class="text-xs tabular-nums text-ink-muted">
                              {props.graph.order
                                .get(row().id ?? '')
                                ?.toLocaleString(formatLocale())}
                            </span>
                            <span dir="auto" class="truncate">
                              {row().text || t('markdownEditor.emptyBlock')}
                            </span>
                          </Button>
                        )}
                      </Key>
                      <Show when={options().length > limit()}>
                        <Button
                          variant="ghost"
                          size="sm"
                          onClick={() => setLimit((value) => value + PAGE_SIZE)}
                        >
                          {t('common.showMore')}
                        </Button>
                      </Show>
                    </section>
                  </Show>
                </>
              )}
            </Show>
          </div>
        </Panel.Body>
      </Panel>
    </Dialog>
  );
}

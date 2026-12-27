import { t } from '@app/lib/i18n';
import { useSplitLayout } from '@components/app/split-layout/layout';
import {
  canOpenInNewTab,
  openInNewTab,
} from '@components/app/tab-layout/open-in-new-tab';
import { openDocument } from '@core/component/LexicalMarkdown/component/core/BlockLink';
import { toast } from '@core/component/Toast/Toast';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { openInNewSplitForMention } from '@core/util/openInNewSplit';
import { openExternalUrl } from '@core/util/url';
import { Button, CopyButton, Input, Tabs } from '@ui';
import type { LexicalEditor } from 'lexical';
import {
  createContext,
  createEffect,
  createMemo,
  createSignal,
  For,
  getOwner,
  on,
  type ParentProps,
  runWithOwner,
  Show,
  useContext,
} from 'solid-js';
import { blockViewLink, blockViewParams } from '../block-view-link';
import { URL_PARAMS } from '../constants';
import { markdownCommentRoute } from '../markdown-route';
import type { BoardHost } from '../primitives/create-board-editor';
import { BOARD_FILES } from '../queries/board-files';
import type { OutlineEdit } from './BlockLayouts';
import { BlockProperties, type PropertyDraft } from './BlockProperties';
import { BlockReferences } from './BlockReferences';
import { BlockViews } from './BlockViews';
import {
  $readProperties,
  $readWorkspace,
  editBlockData,
  MAX_SAVED_VIEWS,
  type SavedView,
  validateWorkspace,
} from './block-data';
import type { OutlineBlock } from './block-outline';
import { WORKSPACE_ROW_LIMIT } from './block-query';
import { createViewRows } from './block-view-rows';
import {
  type BlockViewConfig,
  type BlockViewRow,
  type CardPosition,
  defaultBlockViewConfig,
} from './block-views';
import { $readBoardElements } from './board-elements';
import {
  $outlineObject,
  $outlineOptions,
  applyOutlineChange,
} from './outline-edit';
import { WorkspacePresence } from './WorkspacePresence';

const EditContext = createContext<(row: OutlineBlock) => void>();

export function BlockPropertiesButton(props: { row: OutlineBlock }) {
  const edit = useContext(EditContext);
  return (
    <Show when={props.row.id && edit}>
      <Button variant="ghost" size="sm" onClick={() => edit?.(props.row)}>
        {t('markdownEditor.viewEdit')}
      </Button>
    </Show>
  );
}

type WorkspaceProps = ParentProps<{
  editor: LexicalEditor;
  rows: readonly OutlineBlock[];
  onOpen: (row: OutlineBlock) => void;
  documentId: string;
  allowLinks: boolean;
  canEdit: boolean;
  /** The saved view a link asked for. */
  requestedView?: { name: string };
  /** Whether the document's content has loaded. */
  ready?: boolean;
  split?: boolean;
  toggleSplit?: () => void;
}>;

export function BlockWorkspace(props: WorkspaceProps) {
  return (
    <BlockReferences
      editor={props.editor}
      rows={props.rows}
      onOpen={props.onOpen}
      canEdit={props.canEdit}
      allowLinks={props.allowLinks}
    >
      <WorkspacePanel {...props} />
    </BlockReferences>
  );
}

function WorkspacePanel(props: WorkspaceProps) {
  const editor = props.editor;
  const [selected, setSelected] = createSignal<SavedView>();
  const [config, setConfig] = createSignal<BlockViewConfig>();
  const [draft, setDraft] = createSignal<PropertyDraft>();
  const [warning, setWarning] = createSignal<
    | 'markdownEditor.wsChanged'
    | 'markdownEditor.wsDuplicate'
    | 'markdownEditor.wsViewLimit'
    | 'markdownEditor.wsInvalidView'
  >();
  let viewSurface: HTMLDivElement | undefined;
  let editTrigger: HTMLElement | undefined;
  const [editingRules, setEditingRules] = createSignal(false);
  const [naming, setNaming] = createSignal(false);
  const [viewName, setViewName] = createSignal('');
  const [deleting, setDeleting] = createSignal(false);
  const data = createMemo(() => {
    // The outline is refreshed on every content change, including root-only
    // changes. Avoid projecting every row while reading the outline.
    props.rows;
    return editor.getEditorState().read($readWorkspace);
  });
  const { rows, across, failed, rollupsFailed, truncated } = createViewRows({
    editor,
    documentId: props.documentId,
    outline: () => props.rows,
    config,
  });
  // Opening reads the panel this view sits in from the component's context.
  const owner = getOwner();
  function open(row: BlockViewRow) {
    const { source, id } = row;
    if (!source || !id) return props.onOpen(row);
    runWithOwner(owner, () =>
      openDocument(
        'md',
        source.documentId,
        { [URL_PARAMS.nodeId]: id },
        openInNewSplitForMention(false, true)
      )
    );
  }
  const canEdit = () =>
    props.canEdit && props.allowLinks && editor.isEditable();
  const changed = () =>
    !!selected() &&
    JSON.stringify(selected()?.config) !== JSON.stringify(config());
  createEffect(() => {
    if (!props.canEdit) {
      setDraft(undefined);
      setNaming(false);
      setDeleting(false);
    }
  });
  // Follow saved changes from another editor until this pane has a draft.
  createEffect(() => {
    const current = selected();
    if (!current || changed() || editingRules()) return;
    const next = data()?.views.find((view) => view.name === current.name);
    if (!next) select(defaultBlockViewConfig());
    else if (JSON.stringify(next) !== JSON.stringify(current))
      select(next.config, next);
  });

  // A link can arrive before the document's saved views have.
  const [awaited, setAwaited] = createSignal<string>();
  createEffect(
    on(
      () => props.requestedView,
      (requested) => {
        if (requested && requested.name !== selected()?.name)
          setAwaited(requested.name);
      }
    )
  );
  createEffect(() => {
    const name = awaited();
    const view = name && data()?.views.find((view) => view.name === name);
    if (view) select(view.config, view);
  });

  async function copyLink(view: SavedView) {
    try {
      await navigator.clipboard.writeText(
        blockViewLink(props.documentId, view.name)
      );
      return true;
    } catch {
      toast.failure(t('messageActions.copyLinkFailed'));
      return false;
    }
  }
  function openInTab(view: SavedView) {
    if (!canOpenInNewTab()) {
      openExternalUrl(blockViewLink(props.documentId, view.name), {
        skipInterceptors: true,
      });
      return;
    }
    const content = { type: 'md' as const, id: props.documentId };
    const search = markdownCommentRoute({
      ...content,
      params: blockViewParams(props.documentId, view.name),
    });
    runWithOwner(owner, () => {
      const { openWithSplit } = useSplitLayout();
      openInNewTab(() => openWithSplit(content, { search }));
    });
  }

  function edit(row: OutlineBlock) {
    if (!canEdit()) return;
    const workspace = data();
    const value = editor.getEditorState().read(() => $readProperties(row));
    if (!workspace || !value || !row.id) {
      setWarning('markdownEditor.wsChanged');
      return;
    }
    const active = editor.getRootElement()?.ownerDocument.activeElement;
    editTrigger = active instanceof HTMLElement ? active : undefined;
    setDraft({ row, data: value, workspace });
  }
  function closeProperties() {
    setDraft(undefined);
    queueMicrotask(() => {
      if (!viewSurface?.isConnected) return;
      const target =
        editTrigger?.isConnected && viewSurface.contains(editTrigger)
          ? editTrigger
          : viewSurface.querySelector<HTMLElement>(
              'button:not([disabled]), input:not([disabled])'
            );
      target?.focus({ preventScroll: true });
    });
  }
  /** Sets one property, keeping its type; a property the block lacks is
   * added as text. */
  function setField(row: BlockViewRow, name: string, value: string) {
    const before = editor.getEditorState().read(() => $readProperties(row));
    if (!before) {
      setWarning('markdownEditor.wsChanged');
      return;
    }
    const fields = before.fields.some((f) => f.name === name)
      ? before.fields.map((f) => (f.name === name ? { ...f, value } : f))
      : [...before.fields, { name, type: 'text' as const, value }];
    if (
      !editBlockData(editor, canEdit, {
        kind: 'properties',
        row,
        before,
        value: { ...before, fields },
      })
    )
      setWarning('markdownEditor.wsChanged');
  }
  const outline: OutlineEdit = {
    // Generation marks the editor read-only for a while; offer no moves then.
    options: (row) =>
      canEdit() &&
      editor.getRootElement()?.getAttribute('aria-readonly') !== 'true'
        ? editor.getEditorState().read(() => $outlineOptions(row))
        : undefined,
    move: (row, direction) => {
      if (
        !applyOutlineChange(editor, canEdit, { type: 'move', row, direction })
      )
        setWarning('markdownEditor.wsChanged');
    },
  };
  function move(row: BlockViewRow, value: CardPosition) {
    if (!editBlockData(editor, canEdit, { kind: 'move', row, value }))
      setWarning('markdownEditor.wsChanged');
  }
  const boardElements = createMemo(() => {
    props.rows;
    if (config()?.layout !== 'board' || across()) return [];
    return editor.getEditorState().read($readBoardElements);
  });
  const board: BoardHost = {
    elements: boardElements,
    change: (change) => {
      const ok = editBlockData(editor, canEdit, change);
      if (!ok) setWarning('markdownEditor.wsChanged');
      return ok;
    },
    files: BOARD_FILES,
    open: (element) =>
      runWithOwner(owner, () =>
        openDocument(
          element.fileType,
          element.documentId,
          undefined,
          openInNewSplitForMention(false, true)
        )
      ),
  };
  function select(config?: BlockViewConfig, view?: SavedView) {
    setAwaited(undefined);
    setWarning(undefined);
    setNaming(false);
    setDeleting(false);
    setSelected(view);
    setConfig(config);
  }
  function storeView(action: 'add' | 'update' | 'remove') {
    const current = data();
    const active = selected();
    const options = config();
    const name = action === 'add' ? viewName().trim() : active?.name;
    if (!options || !current || !name) return;
    const views = current.views.slice();
    const index = views.findIndex((v) => v.name === name);
    if (action === 'add' && index !== -1) {
      setWarning('markdownEditor.wsDuplicate');
      return;
    }
    if (action === 'add' && views.length >= MAX_SAVED_VIEWS) {
      setWarning('markdownEditor.wsViewLimit');
      return;
    }
    if (
      action !== 'add' &&
      (index === -1 || JSON.stringify(views[index]) !== JSON.stringify(active))
    ) {
      setWarning('markdownEditor.wsChanged');
      return;
    }
    const view = { name, config: options };
    if (action === 'add') views.push(view);
    else if (action === 'remove') views.splice(index, 1);
    else views[index] = view;
    const value = validateWorkspace({ ...current, views });
    if (!value) {
      setWarning('markdownEditor.wsInvalidView');
      return;
    }
    if (
      !editBlockData(editor, canEdit, {
        kind: 'workspace',
        before: current,
        value,
      })
    ) {
      setWarning('markdownEditor.wsChanged');
      return;
    }
    if (action === 'remove') select(defaultBlockViewConfig());
    else select(options, view);
  }

  return (
    <div class="relative flex min-h-0 min-w-0 grow flex-col">
      <div
        ref={viewSurface}
        class="flex min-h-0 min-w-0 grow flex-col"
        inert={!!draft()}
      >
        <div
          class="ph-no-capture shrink-0 flex-col gap-1.5 border-b border-edge-muted px-3 py-2"
          classList={{ flex: !editingRules(), hidden: editingRules() }}
          inert={editingRules()}
        >
          <div class="flex flex-wrap items-center justify-between gap-1">
            <div class="flex flex-wrap items-center gap-1">
              <Tabs<'outline' | 'views'>
                size="sm"
                touch="grouped"
                aria-label={t('markdownEditor.wsTabs')}
                options={[
                  { value: 'outline', label: t('markdownEditor.wsPlan') },
                  { value: 'views', label: t('markdownEditor.wsViews') },
                ]}
                value={config() ? 'views' : 'outline'}
                onChange={(tab) =>
                  select(tab === 'views' ? defaultBlockViewConfig() : undefined)
                }
              />
              <Show when={props.toggleSplit}>
                <Button
                  size="sm"
                  variant="ghost"
                  onClick={() => props.toggleSplit?.()}
                >
                  {props.split
                    ? t('markdownEditor.wsFull')
                    : t('markdownEditor.wsSplit')}
                </Button>
              </Show>
            </div>
            <WorkspacePresence editor={editor} />
          </div>
          <Show when={data()?.views.length}>
            <div
              class="flex min-w-0 gap-1 overflow-x-auto"
              role="group"
              aria-label={t('markdownEditor.wsTabs')}
            >
              <For each={data()?.views}>
                {(view) => (
                  <Button
                    size="sm"
                    variant="ghost"
                    class="shrink-0"
                    aria-pressed={selected()?.name === view.name}
                    classList={{ 'bg-inset': selected()?.name === view.name }}
                    onClick={() => select(view.config, view)}
                  >
                    <span class="max-w-44 truncate">{view.name}</span>
                    <Show when={selected()?.name === view.name && changed()}>
                      <span role="img" aria-label={t('markdownEditor.wsDraft')}>
                        •
                      </span>
                    </Show>
                  </Button>
                )}
              </For>
            </div>
          </Show>
          <Show when={props.allowLinks && selected()}>
            {(view) => (
              <div class="flex flex-wrap items-center gap-1">
                <Show when={!isTouchDevice()}>
                  <Button
                    size="sm"
                    variant="ghost"
                    onClick={() => openInTab(view())}
                  >
                    {t('entityActions.openInNewTab')}
                  </Button>
                </Show>
                <CopyButton
                  size="sm"
                  variant="ghost"
                  tooltip={t('markdownEditor.wsLinkHint')}
                  onClick={() => copyLink(view())}
                >
                  {t('entityActions.copyLinkCommand')}
                </CopyButton>
              </div>
            )}
          </Show>
          <Show when={config() && props.canEdit && data()}>
            <div class="flex flex-wrap items-center gap-1">
              <Show
                when={!naming()}
                fallback={
                  <>
                    <div class="min-w-24 grow">
                      <Input
                        aria-label={t('markdownEditor.wsName')}
                        placeholder={t('markdownEditor.wsName')}
                        maxlength={80}
                        value={viewName()}
                        onInput={(e) => setViewName(e.currentTarget.value)}
                        onKeyDown={(e) => {
                          e.stopPropagation();
                          if (!e.isComposing && e.key === 'Enter')
                            storeView('add');
                          if (e.key === 'Escape') setNaming(false);
                        }}
                      />
                    </div>
                    <Button
                      size="sm"
                      disabled={!viewName().trim()}
                      onClick={() => storeView('add')}
                    >
                      {t('markdownEditor.outlineApply')}
                    </Button>
                    <Button
                      size="sm"
                      variant="ghost"
                      onClick={() => setNaming(false)}
                    >
                      {t('common.cancel')}
                    </Button>
                    <p class="w-full text-xs text-ink-muted">
                      {t('markdownEditor.wsShared')}
                    </p>
                  </>
                }
              >
                <Button
                  size="sm"
                  variant="ghost"
                  onClick={() => {
                    setViewName('');
                    setDeleting(false);
                    setNaming(true);
                  }}
                >
                  {selected()
                    ? t('markdownEditor.wsNew')
                    : t('markdownEditor.wsSave')}
                </Button>
                <Show when={selected()}>
                  <Show when={changed()}>
                    <Button size="sm" onClick={() => storeView('update')}>
                      {t('markdownEditor.wsUpdate')}
                    </Button>
                    <Button
                      size="sm"
                      variant="ghost"
                      onClick={() => select(selected()?.config, selected())}
                    >
                      {t('markdownEditor.wsReset')}
                    </Button>
                  </Show>
                  <Button
                    size="sm"
                    variant="ghost"
                    onClick={() => {
                      if (deleting()) storeView('remove');
                      else setDeleting(true);
                    }}
                  >
                    {deleting()
                      ? t('markdownEditor.wsConfirm')
                      : t('markdownEditor.wsDelete')}
                  </Button>
                  <Show when={deleting()}>
                    <Button
                      size="sm"
                      variant="ghost"
                      onClick={() => setDeleting(false)}
                    >
                      {t('common.cancel')}
                    </Button>
                  </Show>
                </Show>
              </Show>
            </div>
          </Show>
          <Show when={failed()}>
            <p role="alert" class="text-xs text-failure-ink">
              {t('markdownEditor.viewScopeFailed')}
            </p>
          </Show>
          <Show when={rollupsFailed()}>
            <p role="alert" class="text-xs text-failure-ink">
              {t('markdownEditor.rollupsFailed')}
            </p>
          </Show>
          <Show when={truncated()}>
            <p class="text-xs text-ink-muted">
              {t('markdownEditor.viewScopeTruncated', {
                count: WORKSPACE_ROW_LIMIT,
              })}
            </p>
          </Show>
          <Show when={props.ready && awaited()}>
            {(name) => (
              <p role="status" class="text-xs text-ink-muted">
                {t('markdownEditor.wsViewMissing', { name: name() })}
              </p>
            )}
          </Show>
          <Show when={warning()}>
            {(message) => (
              <p role="alert" class="text-xs text-failure-ink">
                {t(message())}
              </p>
            )}
          </Show>
        </div>
        <Show
          when={config()}
          fallback={
            <EditContext.Provider value={edit}>
              {props.children}
            </EditContext.Provider>
          }
        >
          {(options) => (
            <BlockViews
              rows={rows()}
              config={options()}
              onEditingRules={(editing) => {
                setEditingRules(editing);
                setDeleting(false);
                setNaming(false);
              }}
              onConfig={(next) => {
                setConfig(next);
                setDeleting(false);
              }}
              onOpen={open}
              onEdit={props.canEdit && !across() ? edit : undefined}
              onMove={props.canEdit && !across() ? move : undefined}
              board={across() ? undefined : board}
              onField={props.canEdit && !across() ? setField : undefined}
              outline={props.canEdit && !across() ? outline : undefined}
            />
          )}
        </Show>
      </div>
      <Show when={draft()} keyed>
        {(entry) => (
          <div class="absolute inset-0 z-1 flex min-h-0 flex-col bg-surface">
            <BlockProperties
              draft={entry}
              source={{
                documentId: props.documentId,
                outline: () => props.rows,
                target: (row) =>
                  editor.getEditorState().read(() => $outlineObject(row)),
              }}
              onCancel={closeProperties}
              onSave={(value, template, parent) => {
                const ok = editBlockData(editor, canEdit, {
                  kind: 'properties',
                  row: entry.row,
                  before: entry.data,
                  value,
                  template: template ? entry.workspace : undefined,
                  extends: parent,
                });
                if (ok) closeProperties();
                return ok;
              }}
            />
          </div>
        )}
      </Show>
    </div>
  );
}

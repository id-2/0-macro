import { t } from '@app/lib/i18n';
import ArrowLeft from '@icon/system/regular/arrow-left.svg';
import ArrowsOut from '@icon/system/regular/arrows-out-simple.svg';
import CaretUp from '@icon/system/regular/caret-up.svg';
import More from '@icon/system/regular/dots-three.svg';
import Close from '@icon/system/regular/x.svg';
import { Key } from '@solid-primitives/keyed';
import { Button } from '@ui';
import type { LexicalEditor, NodeKey } from 'lexical';
import { createMemo, createSignal, onCleanup, onMount, Show } from 'solid-js';
import {
  BlockReferenceButton,
  BlockReferenceExcerpts,
} from './BlockReferences';
import { BlockScroll } from './BlockScroll';
import { BlockWorkspace } from './BlockWorkspace';
import {
  $isOutlineTarget,
  $readBlockOutline,
  type OutlineBlock,
  visibleOutlineBlocks,
} from './block-outline';
import { scrollToMarkdownBlock } from './MarkdownOutline';
import { OutlineActions, OutlineInput } from './OutlineActions';
import { applyOutlineChange } from './outline-edit';

export { WorkspaceConnection } from './WorkspacePresence';

/** Mounted only while the plan is open. The editor underneath stays alive. */
export function BlockOutline(props: {
  editor: LexicalEditor;
  split?: boolean;
  toggleSplit?: () => void;
  documentId: string;
  allowLinks: boolean;
  canEdit: boolean;
  scrollContainer: HTMLElement;
  /** The saved view a link asked for. */
  requestedView?: { name: string };
  /** Whether the document's content has loaded. */
  ready?: boolean;
  onClose: () => void;
}) {
  const editor = props.editor;
  const [rows, setRows] = createSignal(
    editor.getEditorState().read($readBlockOutline)
  );
  const [folded, setFolded] = createSignal<NodeKey[]>([]);
  const [branch, setBranch] = createSignal<NodeKey>();
  const [active, setActive] = createSignal<NodeKey>();
  const [adding, setAdding] = createSignal(false);
  const [lostTarget, setLostTarget] = createSignal(false);
  const collapsed = createMemo(() => new Set(folded()));
  const visible = createMemo(() =>
    visibleOutlineBlocks(rows(), branch(), collapsed())
  );
  let list: HTMLDivElement | undefined;
  let close: HTMLButtonElement | undefined;
  let actionsTrigger: HTMLButtonElement | undefined;
  let actionsRow: HTMLDivElement | undefined;

  // The title menu restores focus to its trigger on a deferred close.
  // Only reclaim that fallback focus. A user may already be on a row.
  onMount(() => {
    let timer: number | undefined;
    queueMicrotask(() => {
      if (!close?.isConnected) return;
      timer = window.setTimeout(() => {
        if (
          document.activeElement?.matches(
            '[aria-haspopup][aria-expanded="false"], body'
          )
        ) {
          close?.focus({ preventScroll: true });
        }
      }, 0);
    });
    onCleanup(() => window.clearTimeout(timer));
  });

  onCleanup(
    editor.registerUpdateListener(
      ({ editorState, dirtyElements, dirtyLeaves }) => {
        if (!dirtyElements.size && !dirtyLeaves.size) return;
        const next = editorState.read($readBlockOutline);
        const focusInActionsRow = actionsRow?.contains(document.activeElement);
        setRows(next);
        if (active() && !next.some((row) => row.key === active())) {
          closeActions(!!focusInActionsRow);
          setLostTarget(true);
        }
        if (branch() && !next.some((row) => row.key === branch())) {
          setBranch(undefined);
          setLostTarget(true);
        }
      }
    )
  );

  function closeActions(restoreFocus = true) {
    // Keep keyboard navigation inside the plan when its focused action
    // or input is about to be removed.
    if (restoreFocus)
      (actionsTrigger?.isConnected ? actionsTrigger : close)?.focus({
        preventScroll: true,
      });
    setActive(undefined);
  }

  function focusBranch(key?: NodeKey) {
    setActive(undefined);
    setBranch(key);
    setFolded((keys) => keys.filter((k) => k !== key));
    if (list) list.scrollTop = 0;
    close?.focus({ preventScroll: true });
  }

  function openSource(row: OutlineBlock) {
    const exists = editor.getEditorState().read(() => $isOutlineTarget(row));
    if (
      !exists ||
      !scrollToMarkdownBlock(editor, props.scrollContainer, row.key)
    ) {
      setLostTarget(true);
      return;
    }
    setLostTarget(false);
    if (!props.split) props.onClose();
  }

  return (
    <nav
      aria-label={t('markdownEditor.blockOutline')}
      class="ph-no-capture absolute inset-0 z-1 flex flex-col bg-surface text-ink touch:pt-(--mobile-content-inset-top) touch:pb-(--mobile-content-inset-bottom) print:hidden"
      onKeyDown={(event) => {
        // A portaled dialog owns its own Escape even though Solid bubbles
        // keyboard events through the component that opened it.
        if (
          event.isComposing ||
          event.key !== 'Escape' ||
          !event.currentTarget.contains(event.target) ||
          event.defaultPrevented
        )
          return;
        event.preventDefault();
        event.stopPropagation();
        if (active()) closeActions();
        else if (branch()) focusBranch();
        else props.onClose();
      }}
    >
      <div class="flex items-center gap-2 border-b border-edge-muted px-4 py-2">
        <Show when={branch()}>
          <Button variant="ghost" size="sm" onClick={() => focusBranch()}>
            <ArrowLeft />
            {t('common.back')}
          </Button>
        </Show>
        <span class="grow text-sm font-medium">
          {t('markdownEditor.blockOutline')}
        </span>
        <Button
          ref={(el) => {
            close = el;
          }}
          variant="ghost"
          size="icon-md"
          data-block-outline-close=""
          aria-label={t('common.close')}
          tooltip={t('common.close')}
          onClick={props.onClose}
        >
          <Close class="size-4 touch:size-5" />
        </Button>
      </div>
      <Show when={lostTarget()}>
        <div role="status" class="px-5 py-2 text-sm text-ink-muted">
          {t('markdownEditor.blockGone')}
        </div>
      </Show>
      <BlockWorkspace
        split={props.split}
        toggleSplit={props.toggleSplit}
        editor={editor}
        rows={rows()}
        onOpen={openSource}
        canEdit={props.canEdit}
        documentId={props.documentId}
        allowLinks={props.allowLinks}
        requestedView={props.requestedView}
        ready={props.ready}
      >
        <BlockScroll
          scrollRef={(el) => {
            list = el;
          }}
        >
          <div class="mx-auto max-w-3xl px-3 py-4">
            <Key
              each={visible()}
              by="key"
              fallback={
                <div class="p-3 text-sm text-ink-muted">
                  <p>{t('common.emptyCollection')}</p>
                  <Show when={props.canEdit}>
                    <Show
                      when={adding()}
                      fallback={
                        <Button
                          variant="ghost"
                          size="md"
                          onClick={() => setAdding(true)}
                        >
                          {t('markdownEditor.outlineFirst')}
                        </Button>
                      }
                    >
                      <OutlineInput
                        label={t('markdownEditor.outlineFirst')}
                        onCancel={() => setAdding(false)}
                        apply={(text) => {
                          const applied = applyOutlineChange(
                            editor,
                            () => props.canEdit,
                            { type: 'first', text }
                          );
                          if (applied) setAdding(false);
                          return applied;
                        }}
                      />
                    </Show>
                  </Show>
                </div>
              }
            >
              {(row) => {
                let element: HTMLDivElement | undefined;
                const expanded = () => !collapsed().has(row().key);
                const foldLabel = () =>
                  expanded()
                    ? t('markdownEditor.collapseSection')
                    : t('markdownEditor.expandSection');
                return (
                  <div
                    ref={(el) => {
                      element = el;
                    }}
                  >
                    <div
                      class="flex items-center gap-1 py-0.5"
                      style={{
                        'padding-inline-start': `min(${Math.min(10, row().depth - (visible()[0]?.depth ?? 0)) * 1.15}rem, 32%)`,
                      }}
                    >
                      <Show
                        when={row().hasChildren}
                        fallback={
                          <span
                            aria-hidden="true"
                            class="w-8 shrink-0 text-center text-ink-muted"
                          >
                            •
                          </span>
                        }
                      >
                        <Button
                          variant="ghost"
                          size="icon-md"
                          aria-label={foldLabel()}
                          tooltip={foldLabel()}
                          aria-expanded={expanded()}
                          onClick={() => {
                            const key = row().key;
                            setFolded((keys) =>
                              keys.includes(key)
                                ? keys.filter((k) => k !== key)
                                : [...keys, key]
                            );
                          }}
                        >
                          <CaretUp classList={{ 'rotate-180': expanded() }} />
                        </Button>
                      </Show>
                      <Button
                        variant="row"
                        size="md"
                        class="min-w-0 flex-1 shrink h-auto min-h-8 justify-start whitespace-normal text-left"
                        onClick={() => openSource(row())}
                      >
                        <span
                          class="min-w-0 wrap-anywhere"
                          classList={{ 'font-semibold': row().heading }}
                        >
                          {row().text || t('markdownEditor.emptyBlock')}
                        </span>
                      </Button>
                      <BlockReferenceButton row={row()} linkedOnly />
                      <Show when={row().hasChildren && branch() !== row().key}>
                        <Button
                          variant="ghost"
                          size="icon-md"
                          aria-label={t('markdownEditor.focusBranch')}
                          tooltip={t('markdownEditor.focusBranch')}
                          onClick={() => focusBranch(row().key)}
                        >
                          <ArrowsOut />
                        </Button>
                      </Show>
                      <Show
                        when={props.canEdit || (props.allowLinks && row().id)}
                      >
                        <Button
                          size="icon-md"
                          variant="ghost"
                          aria-label={t('markdownEditor.outlineActions')}
                          tooltip={t('markdownEditor.outlineActions')}
                          aria-expanded={active() === row().key}
                          onClick={(event) => {
                            actionsTrigger = event.currentTarget;
                            actionsRow = element;
                            setLostTarget(false);
                            setActive(
                              active() === row().key ? undefined : row().key
                            );
                          }}
                        >
                          <More />
                        </Button>
                      </Show>
                    </div>
                    <BlockReferenceExcerpts row={row()} onOpen={openSource} />
                    <Show
                      when={
                        active() === row().key &&
                        (props.canEdit ? 'edit' : 'view')
                      }
                      keyed
                    >
                      {(_mode) => (
                        <OutlineActions
                          editor={editor}
                          row={row()}
                          documentId={props.documentId}
                          allowLinks={props.allowLinks}
                          canEdit={props.canEdit}
                          onClose={closeActions}
                          onMissing={() => setLostTarget(true)}
                        />
                      )}
                    </Show>
                  </div>
                );
              }}
            </Key>
          </div>
        </BlockScroll>
      </BlockWorkspace>
    </nav>
  );
}

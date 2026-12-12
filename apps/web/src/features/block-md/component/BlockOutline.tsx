import { t } from '@app/lib/i18n';
import ArrowLeft from '@icon/system/regular/arrow-left.svg';
import ArrowsOut from '@icon/system/regular/arrows-out-simple.svg';
import CaretUp from '@icon/system/regular/caret-up.svg';
import Close from '@icon/system/regular/x.svg';
import { Key } from '@solid-primitives/keyed';
import { Button, Scroll } from '@ui';
import type { LexicalEditor, NodeKey } from 'lexical';
import { createMemo, createSignal, onCleanup, onMount, Show } from 'solid-js';
import {
  $isOutlineTarget,
  $readBlockOutline,
  type OutlineBlock,
  visibleOutlineBlocks,
} from './block-outline';
import { scrollToMarkdownBlock } from './MarkdownOutline';

/** Mounted only while the plan is open. The editor underneath stays alive. */
export function BlockOutline(props: {
  editor: LexicalEditor;
  scrollContainer: HTMLElement;
  onClose: () => void;
}) {
  const editor = props.editor;
  const [rows, setRows] = createSignal(
    editor.getEditorState().read($readBlockOutline)
  );
  const [folded, setFolded] = createSignal<NodeKey[]>([]);
  const [branch, setBranch] = createSignal<NodeKey>();
  const [lostTarget, setLostTarget] = createSignal(false);
  const collapsed = createMemo(() => new Set(folded()));
  const visible = createMemo(() =>
    visibleOutlineBlocks(rows(), branch(), collapsed())
  );
  let list: HTMLDivElement | undefined;
  let close: HTMLButtonElement | undefined;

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
        setRows(next);
        if (branch() && !next.some((row) => row.key === branch())) {
          setBranch(undefined);
          setLostTarget(true);
        }
      }
    )
  );

  function focusBranch(key?: NodeKey) {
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
    props.onClose();
  }

  return (
    <nav
      aria-label={t('markdownEditor.blockOutline')}
      class="absolute inset-0 z-1 flex flex-col bg-surface text-ink touch:pt-(--mobile-content-inset-top) touch:pb-(--mobile-content-inset-bottom) print:hidden"
      onKeyDown={(event) => {
        if (event.key !== 'Escape') return;
        event.preventDefault();
        event.stopPropagation();
        if (branch()) focusBranch();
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
          <Close />
        </Button>
      </div>
      <Show when={lostTarget()}>
        <div role="status" class="px-5 py-2 text-sm text-ink-muted">
          {t('markdownEditor.blockGone')}
        </div>
      </Show>
      <Scroll
        scrollRef={(el) => {
          list = el;
        }}
      >
        <div class="mx-auto max-w-3xl px-3 py-4">
          <Key
            each={visible()}
            by="key"
            fallback={
              <p class="p-3 text-sm text-ink-muted">
                {t('common.emptyCollection')}
              </p>
            }
          >
            {(row) => {
              const expanded = () => !collapsed().has(row().key);
              const foldLabel = () =>
                expanded()
                  ? t('markdownEditor.collapseSection')
                  : t('markdownEditor.expandSection');
              return (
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
                </div>
              );
            }}
          </Key>
        </div>
      </Scroll>
    </nav>
  );
}

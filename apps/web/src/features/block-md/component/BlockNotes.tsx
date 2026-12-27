import { t } from '@app/lib/i18n';
import Note from '@icon/system/regular/note.svg';
import Pencil from '@icon/system/regular/pencil-simple.svg';
import Trash from '@icon/system/regular/trash.svg';
import { Key } from '@solid-primitives/keyed';
import { createElementSize } from '@solid-primitives/resize-observer';
import { Button, TextField } from '@ui';
import type { LexicalEditor } from 'lexical';
import { nanoid } from 'nanoid';
import {
  createEffect,
  createSignal,
  For,
  onCleanup,
  type ParentProps,
  Show,
} from 'solid-js';
import { editBlockData } from './block-data';
import {
  $noteSource,
  $readMarginNotes,
  type BlockNote,
  locatePhrase,
  noteAnchor,
} from './block-notes';
import type { OutlineBlock } from './block-outline';
import { scrollToMarkdownBlock } from './MarkdownOutline';

type NoteProps = {
  row: OutlineBlock;
  editor: LexicalEditor;
  canEdit: boolean;
};

export function BlockNoteEditor(props: NoteProps) {
  const [open, setOpen] = createSignal(false);
  const [added, setAdded] = createSignal(false);
  return (
    <>
      <Button
        size="icon-md"
        variant="ghost"
        aria-label={t('markdownEditor.noteNew')}
        tooltip={t('markdownEditor.noteNew')}
        aria-expanded={open()}
        onClick={() => {
          setOpen(!open());
          setAdded(false);
        }}
      >
        <Note />
      </Button>
      <Show when={added()}>
        <span class="text-sm text-ink-muted" role="status">
          {t('markdownEditor.noteAdded')}
        </span>
      </Show>
      <Show when={open() && props.canEdit}>
        <NoteForm
          {...props}
          onDone={(saved) => {
            setOpen(false);
            setAdded(saved);
          }}
        />
      </Show>
    </>
  );
}

function NoteForm(
  props: NoteProps & { before?: BlockNote; onDone: (saved: boolean) => void }
) {
  const { editor, row, before } = props;
  const [source, setSource] = createSignal(
    editor.getEditorState().read(() => $noteSource(row))
  );
  onCleanup(
    editor.registerUpdateListener(
      ({ editorState, dirtyElements, dirtyLeaves }) => {
        if (!dirtyElements.size && !dirtyLeaves.size) return;
        setSource(editorState.read(() => $noteSource(row)));
      }
    )
  );
  const [body, setBody] = createSignal(before?.body ?? '');
  const [target, setTarget] = createSignal(before?.anchor);
  const [error, setError] = createSignal(false);
  const [selectionRejected, setSelectionRejected] = createSignal(false);
  const phrase = () => {
    const value = target();
    const text = source();
    if (text && value) return locatePhrase(text, value)?.phrase;
  };
  const save = () => {
    if (!row.id || !body().trim() || (target() && !phrase())) return;
    const value = {
      id: before?.id ?? nanoid(),
      block: row.id,
      body: body().trim(),
      anchor: target(),
    };
    if (
      editBlockData(editor, () => props.canEdit, {
        kind: 'note',
        change: { row, before, value },
      })
    )
      props.onDone(true);
    else setError(true);
  };
  return (
    <div
      class="ph-no-capture flex w-full min-w-0 flex-col gap-2 text-sm"
      onKeyDown={(event) => {
        event.stopPropagation();
        if (event.key === 'Escape' && !event.isComposing) props.onDone(false);
      }}
    >
      <Show when={source()}>
        <TextField value={source()} readOnly>
          <TextField.Label>{t('markdownEditor.noteTarget')}</TextField.Label>
          <TextField.TextArea
            rows={3}
            class="select-text"
            onSelect={(event) => {
              const box = event.currentTarget;
              if (box.selectionStart !== box.selectionEnd) {
                const anchor = noteAnchor(
                  box.value,
                  box.selectionStart,
                  box.selectionEnd
                );
                setSelectionRejected(!anchor);
                if (anchor) {
                  setTarget(anchor);
                  setError(false);
                }
              }
            }}
          />
        </TextField>
      </Show>
      <Show when={selectionRejected()}>
        <p role="alert" class="text-xs text-failure-ink">
          {t('markdownEditor.noteSelectionInvalid')}
        </p>
      </Show>
      <Show when={target()}>
        <div class="flex flex-wrap items-center gap-1">
          <span class="min-w-0 truncate text-xs text-ink-muted">
            {phrase() ?? t('markdownEditor.noteMissing')}
          </span>
          <Button
            variant="ghost"
            size="sm"
            onClick={() => {
              setTarget(undefined);
              setError(false);
              setSelectionRejected(false);
            }}
          >
            {t('markdownEditor.noteAll')}
          </Button>
        </div>
      </Show>
      <TextField value={body()} onChange={setBody}>
        <TextField.Label>{t('markdownEditor.noteBody')}</TextField.Label>
        <TextField.TextArea rows={3} maxLength={2000} />
      </TextField>
      <p class="text-xs text-ink-muted">{t('markdownEditor.noteShared')}</p>
      <Show when={error()}>
        <p role="alert" class="text-xs text-failure-ink">
          {t('markdownEditor.noteChanged')}
        </p>
      </Show>
      <div class="flex flex-wrap gap-1">
        <Button
          size="sm"
          disabled={!body().trim() || (!!target() && !phrase())}
          onClick={save}
        >
          {t('markdownEditor.outlineApply')}
        </Button>
        <Button size="sm" variant="ghost" onClick={() => props.onDone(false)}>
          {t('common.cancel')}
        </Button>
      </div>
    </div>
  );
}

type NoteRow = ReturnType<typeof $readMarginNotes>[number];
type ReaderProps = {
  editor?: LexicalEditor;
  scrollContainer?: HTMLElement;
  canEdit: boolean;
  /** The guide layout gives the notes the wider 320px right column. */
  guide?: boolean;
};

// Resolve the range against the actual text in this editor only. An embed or
// formatting wrapper may change the DOM representation. Do not approximate.
function phraseRange(block: HTMLElement, item: NoteRow) {
  const phrase = item.phrase;
  if (!phrase || !item.entry.anchor) return;
  const walker = block.ownerDocument.createTreeWalker(
    block,
    NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT,
    {
      acceptNode(node) {
        // The source preview excludes nested lists. Exclude those same direct
        // children from offsets. A spanning DOM Range is checked below too.
        if (
          node.parentNode === block &&
          (node.nodeName === 'UL' || node.nodeName === 'OL')
        )
          return NodeFilter.FILTER_REJECT;
        return node.nodeType === Node.TEXT_NODE
          ? NodeFilter.FILTER_ACCEPT
          : NodeFilter.FILTER_SKIP;
      },
    }
  );
  const nodes: Node[] = [];
  for (let node = walker.nextNode(); node; node = walker.nextNode())
    nodes.push(node);
  const text = nodes.map((node) => node.textContent ?? '').join('');
  if (!text || locatePhrase(text, item.entry.anchor)?.start !== phrase.start)
    return;
  let offset = 0;
  const end = phrase.start + phrase.phrase.length;
  const range = block.ownerDocument.createRange();
  for (const node of nodes) {
    const next = offset + (node.textContent?.length ?? 0);
    if (offset <= phrase.start && phrase.start < next)
      range.setStart(node, phrase.start - offset);
    if (end <= next) {
      range.setEnd(node, end - offset);
      // A single DOM Range cannot skip a list between two text nodes. Fall
      // back to the block instead of highlighting another item's content.
      return range.toString() === phrase.phrase ? range : undefined;
    }
    offset = next;
  }
}

function NoteCard(
  props: ReaderProps & { item: NoteRow; openSource: () => void }
) {
  const [action, setAction] = createSignal<{
    before: BlockNote;
    mode: 'edit' | 'delete';
  }>();
  const [error, setError] = createSignal(false);
  function remove() {
    const before = action()?.before;
    if (!props.editor || !before) return;
    if (
      !editBlockData(props.editor, () => props.canEdit, {
        kind: 'note',
        change: { before },
      })
    ) {
      setAction(undefined);
      setError(true);
    }
  }
  return (
    <article class="flex shrink-0 flex-col gap-1 rounded-lg bg-surface-2 p-3 text-sm text-ink">
      <Show
        when={props.item.row}
        fallback={
          <p class="text-xs text-ink-muted">{t('markdownEditor.noteOrphan')}</p>
        }
      >
        {(source) => (
          <>
            <Button
              variant="row"
              size="sm"
              onClick={props.openSource}
              aria-label={t('markdownEditor.noteSource')}
              class="min-w-0 justify-start"
            >
              <span class="truncate">
                {props.item.phrase?.phrase ??
                  (source().text || t('markdownEditor.emptyBlock'))}
              </span>
            </Button>
            <Show when={props.item.entry.anchor && !props.item.phrase}>
              <p class="text-xs text-ink-muted">
                {t('markdownEditor.noteMissing')}
              </p>
            </Show>
          </>
        )}
      </Show>
      <Show
        when={
          props.canEdit &&
          props.item.row &&
          props.editor &&
          action()?.mode === 'edit' &&
          action()
        }
        keyed
        fallback={
          <>
            <p class="select-text whitespace-pre-wrap wrap-anywhere leading-relaxed">
              {props.item.entry.body}
            </p>
            <Show when={props.canEdit}>
              <div class="flex flex-wrap items-center justify-end gap-1">
                <Show
                  when={action()?.mode === 'delete'}
                  fallback={
                    <>
                      <Show when={props.item.row}>
                        <Button
                          size="icon-sm"
                          variant="ghost"
                          aria-label={t('markdownEditor.noteEdit')}
                          tooltip={t('markdownEditor.noteEdit')}
                          onClick={() => {
                            setError(false);
                            setAction({
                              before: props.item.entry,
                              mode: 'edit',
                            });
                          }}
                        >
                          <Pencil />
                        </Button>
                      </Show>
                      <Button
                        size="icon-sm"
                        variant="ghost"
                        aria-label={t('markdownEditor.noteRemove')}
                        tooltip={t('markdownEditor.noteRemove')}
                        onClick={() => {
                          setError(false);
                          setAction({
                            before: props.item.entry,
                            mode: 'delete',
                          });
                        }}
                      >
                        <Trash />
                      </Button>
                    </>
                  }
                >
                  <Button size="sm" onClick={remove}>
                    {t('markdownEditor.noteDelete')}
                  </Button>
                  <Button
                    size="sm"
                    variant="ghost"
                    onClick={() => setAction(undefined)}
                  >
                    {t('common.cancel')}
                  </Button>
                </Show>
              </div>
            </Show>
          </>
        }
      >
        {(active) => (
          <NoteForm
            editor={props.editor!}
            row={props.item.row!}
            before={active.before}
            canEdit={props.canEdit}
            onDone={() => setAction(undefined)}
          />
        )}
      </Show>
      <Show when={error()}>
        <p role="alert" class="text-xs text-failure-ink">
          {t('markdownEditor.noteChanged')}
        </p>
      </Show>
    </article>
  );
}

export function MarginReader(props: ParentProps<ReaderProps>) {
  const [notes, setNotes] = createSignal<NoteRow[]>([]);
  const [container, setContainer] = createSignal<HTMLDivElement>();
  const size = createElementSize(container);
  // The guide layout keeps its full 768px column (plus padding) beside the
  // wider 320px notes; elsewhere the notes take room from the text sooner.
  const beside = () =>
    notes().length > 0 &&
    (size.width ?? 0) >= (props.guide ? 768 + 48 + 320 + 16 : 860);
  const [marks, setMarks] = createSignal<DOMRect[]>([]);
  let timeout: number | undefined;
  let rail: HTMLElement | undefined;
  onCleanup(() => window.clearTimeout(timeout));

  createEffect(() => {
    const editor = props.editor;
    if (!editor) {
      setNotes([]);
      return;
    }
    setNotes(editor.getEditorState().read($readMarginNotes));
    onCleanup(
      editor.registerUpdateListener(
        ({ editorState, dirtyElements, dirtyLeaves }) => {
          if (!dirtyElements.size && !dirtyLeaves.size) return;
          setMarks([]);
          setNotes(editorState.read($readMarginNotes));
        }
      )
    );
  });

  // The margin shares the document's scroll container. Measure all sources
  // before changing card positions, then stack adjacent notes without overlap.
  createEffect(() => {
    const editor = props.editor;
    const current = notes();
    const wide = beside();
    if (!current.length || !editor) return;
    let frame: number | undefined;
    const observer = new ResizeObserver(schedule);
    const observed = new WeakSet<HTMLElement>();
    function schedule() {
      if (frame === undefined) frame = requestAnimationFrame(layout);
    }
    function layout() {
      frame = undefined;
      if (!rail || !editor) return;
      const top = rail.getBoundingClientRect().top;
      let bottom = 0;
      const elements = Array.from(
        rail.querySelectorAll<HTMLElement>(':scope > article')
      );
      for (const element of elements) {
        if (!observed.has(element)) {
          observed.add(element);
          observer.observe(element);
        }
      }
      const margins = elements.map((card, i) => {
        const item = current[i];
        if (!wide || !item) return 0;
        const block = item.row && editor.getElementByKey(item.row.key);
        const anchor =
          block &&
          (phraseRange(block, item)?.getBoundingClientRect() ??
            block.getBoundingClientRect());
        const y = Math.max(bottom, anchor ? anchor.top - top : 0);
        const margin = y - bottom;
        bottom = y + card.getBoundingClientRect().height + 12;
        return margin;
      });
      elements.forEach((card, i) => {
        card.style.marginTop = margins[i] + 'px';
      });
    }
    const root = editor.getRootElement();
    if (root) observer.observe(root);
    const host = container();
    if (host) observer.observe(host);
    schedule();
    onCleanup(() => {
      observer.disconnect();
      if (frame !== undefined) cancelAnimationFrame(frame);
    });
  });

  function showSource(item: NoteRow) {
    const { editor, scrollContainer } = props;
    const host = container();
    if (!host || !editor || !item.row || !scrollContainer) return;
    if (!scrollToMarkdownBlock(editor, scrollContainer, item.row.key)) return;
    const block = editor.getElementByKey(item.row.key);
    if (!block) return;
    const range = phraseRange(block, item);
    if (range)
      scrollContainer.scrollTop +=
        range.getBoundingClientRect().top - block.getBoundingClientRect().top;
    const parent = host.getBoundingClientRect();
    const rectangles = range
      ? Array.from(range.getClientRects())
      : [block.getBoundingClientRect()];
    setMarks(
      rectangles.map(
        (rect) =>
          new DOMRect(
            rect.left - parent.left,
            rect.top - parent.top,
            rect.width,
            rect.height
          )
      )
    );
    window.clearTimeout(timeout);
    timeout = window.setTimeout(() => setMarks([]), 1500);
  }

  return (
    <div
      ref={setContainer}
      class="relative min-w-0"
      classList={{ flex: beside() }}
    >
      <div class="min-w-0 flex-1">{props.children}</div>
      <Show when={notes().length}>
        <aside
          ref={rail}
          aria-label={t('markdownEditor.noteTitle')}
          class="ph-no-capture flex min-w-0 flex-col gap-3 pb-8"
          classList={{
            'shrink-0 pr-4': beside(),
            'w-64': beside() && !props.guide,
            'w-80': beside() && !!props.guide,
            'mx-auto max-w-3xl px-6': !beside(),
          }}
        >
          <Show when={!beside()}>
            <h2 class="font-semibold text-ink">
              {t('markdownEditor.noteTitle')}
            </h2>
          </Show>
          <Key each={notes()} by={(item) => item.entry.id}>
            {(item) => (
              <NoteCard
                item={item()}
                editor={props.editor}
                canEdit={props.canEdit}
                openSource={() => showSource(item())}
              />
            )}
          </Key>
        </aside>
      </Show>
      <For each={marks()}>
        {(rect) => (
          <div
            aria-hidden="true"
            class="absolute pointer-events-none z-1 rounded bg-accent/20"
            style={{
              left: rect.x + 'px',
              top: rect.y + 'px',
              width: rect.width + 'px',
              height: rect.height + 'px',
            }}
          />
        )}
      </For>
    </div>
  );
}

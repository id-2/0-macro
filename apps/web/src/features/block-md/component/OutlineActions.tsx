import { t } from '@app/lib/i18n';
import { useSplitLayout } from '@components/app/split-layout/layout';
import { DocumentSearch } from '@core/component/LexicalMarkdown/component/decorator/SyncedBlockPicker';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import { getWebOrigin } from '@core/util/webOrigin';
import MoveTo from '@icon/system/regular/arrow-bend-up-right.svg';
import Down from '@icon/system/regular/arrow-down.svg';
import ArrowSquareOut from '@icon/system/regular/arrow-square-out.svg';
import Up from '@icon/system/regular/arrow-up.svg';
import Permalink from '@icon/system/regular/link.svg';
import Link from '@icon/system/regular/link-simple.svg';
import ListChecks from '@icon/system/regular/list-checks.svg';
import Pencil from '@icon/system/regular/pencil-simple.svg';
import Plus from '@icon/system/regular/plus.svg';
import Indent from '@icon/system/regular/text-indent.svg';
import Outdent from '@icon/system/regular/text-outdent.svg';
import { useNavigate } from '@solidjs/router';
import { Button, Input } from '@ui';
import type { LexicalEditor } from 'lexical';
import { createMemo, createSignal, onMount, Show } from 'solid-js';
import { BlockNoteEditor } from './BlockNotes';
import { BlockReferenceButton } from './BlockReferences';
import { BlockPropertiesButton } from './BlockWorkspace';
import { $canMoveToDocument, moveBlockToDocument } from './block-move';
import {
  $canConvertToTask,
  convertBlockToTask,
  registerBlockObject,
  registerTask,
} from './block-object-commands';
import type { OutlineBlock } from './block-outline';
import {
  $outlineLink,
  $outlineObject,
  $outlineOptions,
  $uniqueTarget,
  applyOutlineChange,
  type OutlineMove,
} from './outline-edit';

export function OutlineInput(props: {
  label: string;
  initial?: string;
  onCancel: () => void;
  apply: (text: string) => boolean;
}) {
  const [text, setText] = createSignal(props.initial ?? '');
  const [changed, setChanged] = createSignal(false);
  let field: HTMLInputElement | undefined;
  onMount(() => field?.focus());
  function save() {
    if (!text().trim()) return;
    if (!props.apply(text())) setChanged(true);
  }
  return (
    <div class="ph-no-capture flex min-w-0 flex-col gap-1.5">
      <Input
        ref={(el) => {
          field = el;
        }}
        aria-label={props.label}
        placeholder={props.label}
        value={text()}
        onInput={(event) => setText(event.currentTarget.value)}
        onKeyDown={(event) => {
          if (event.isComposing) return;
          event.stopPropagation();
          if (event.key === 'Enter') {
            event.preventDefault();
            save();
          } else if (event.key === 'Escape') {
            event.preventDefault();
            props.onCancel();
          }
        }}
      />
      <Show when={changed()}>
        <p role="alert" class="text-sm text-failure-ink">
          {t('markdownEditor.outlineChanged')}
        </p>
      </Show>
      <div class="flex flex-wrap items-center gap-1">
        <Button size="sm" disabled={!text().trim()} onClick={save}>
          {t('markdownEditor.outlineApply')}
        </Button>
        <Button size="sm" variant="ghost" onClick={props.onCancel}>
          {t('common.cancel')}
        </Button>
      </div>
    </div>
  );
}

export function OutlineActions(props: {
  row: OutlineBlock;
  editor: LexicalEditor;
  canEdit: boolean;
  documentId: string;
  allowLinks: boolean;
  onMissing: () => void;
  onClose: () => void;
}) {
  const [draft, setDraft] = createSignal<{
    row: OutlineBlock;
    before?: string;
  }>();
  const [copy, setCopy] = createSignal<'copied' | 'failed' | { url: string }>();
  const navigate = useNavigate();
  const { openWithSplit } = useSplitLayout();
  const [moving, setMoving] = createSignal<'pick' | 'busy'>();
  const object = createMemo(() => {
    const row = props.row;
    return props.editor.getEditorState().read(() => $outlineObject(row));
  });
  const convertible = createMemo(() => {
    const row = props.row;
    return props.editor.getEditorState().read(() => {
      const node = $uniqueTarget(row);
      return !!node && $canConvertToTask(node);
    });
  });
  const movable = createMemo(() => {
    const row = props.row;
    return props.editor.getEditorState().read(() => {
      const node = $uniqueTarget(row);
      return !!node && $canMoveToDocument(node);
    });
  });
  let editButton: HTMLButtonElement | undefined;
  let insertButton: HTMLButtonElement | undefined;
  const options = createMemo(() => {
    const row = props.row;
    return props.editor.getEditorState().read(() => $outlineOptions(row));
  });
  const canEdit = () => props.canEdit;
  function cancelDraft() {
    const inserting = draft()?.before === undefined;
    setDraft(undefined);
    queueMicrotask(() => {
      const button = inserting ? insertButton : editButton;
      if (button?.isConnected) button.focus({ preventScroll: true });
    });
  }
  function move(direction: OutlineMove) {
    if (
      !applyOutlineChange(props.editor, canEdit, {
        type: 'move',
        row: props.row,
        direction,
      })
    )
      props.onMissing();
  }
  /** The block's object id, registering the block on first use. */
  async function objectId() {
    const target = object();
    if (!target) {
      props.onMissing();
      return;
    }
    const result = await registerBlockObject(props.documentId, target);
    if (result.isOk()) return result.value.objectId;
    setCopy('failed');
  }
  async function copyPermalink() {
    const id = await objectId();
    if (!id) return;
    const url = `${getWebOrigin()}/app/block/${id}`;
    try {
      await navigator.clipboard.writeText(url);
      setCopy('copied');
    } catch {
      setCopy({ url });
    }
  }
  function convertToTask() {
    const row = props.row;
    // The row must still name its block; a stale row converts nothing.
    const key = props.editor
      .getEditorState()
      .read(() => $uniqueTarget(row)?.getKey());
    const nodeId = key && convertBlockToTask(props.editor, key);
    if (!nodeId) return props.onMissing();
    fireAndForget(
      registerTask(props.documentId, nodeId),
      'block-object-convert'
    );
  }
  async function moveToDocument(toDocumentId: string) {
    const row = props.row;
    const key = props.editor
      .getEditorState()
      .read(() => $uniqueTarget(row)?.getKey());
    if (!key) return props.onMissing();
    setMoving('busy');
    const outcome = await moveBlockToDocument({
      editor: props.editor,
      documentId: props.documentId,
      key,
      toDocumentId,
    }).catch(() => 'failed' as const);
    const open = {
      label: t('markdownEditor.moveToDocumentOpen'),
      icon: ArrowSquareOut,
      trailingIcon: true,
      onClick: () =>
        openWithSplit({ type: 'md', id: toDocumentId }, { referredFrom: null }),
    };
    switch (outcome) {
      case 'moved':
        toast.success(t('markdownEditor.moveToDocumentDone'), {
          actions: [open],
        });
        return props.onClose();
      case 'link-failed':
        toast.failure(t('markdownEditor.moveToDocumentLinkFailed'), {
          actions: [open],
        });
        return props.onClose();
      case 'discussion-failed':
        toast.failure(t('markdownEditor.moveToDocumentDiscussionFailed'), {
          actions: [open],
        });
        return props.onClose();
      case 'missing':
        setMoving(undefined);
        return props.onMissing();
      case 'readonly':
        toast.failure(t('markdownEditor.moveToDocumentReadonly'));
        return setMoving('pick');
      case 'failed':
        toast.failure(t('markdownEditor.moveToDocumentFailed'));
        return setMoving('pick');
      default: {
        const copied = await navigator.clipboard
          .writeText(outcome.lost)
          .then(() => true)
          .catch(() => false);
        toast.failure(t('markdownEditor.moveToDocumentLost'), {
          subtext: copied
            ? t('markdownEditor.moveToDocumentLostCopied')
            : outcome.lost,
        });
        return props.onClose();
      }
    }
  }
  async function openAsPage() {
    const id = await objectId();
    if (id) navigate(`/block/${id}`);
  }
  async function copyLink() {
    if (!props.allowLinks) return;
    const url = props.editor
      .getEditorState()
      .read(() => $outlineLink(props.row, props.documentId));
    if (!url) return props.onMissing();
    try {
      await navigator.clipboard.writeText(url);
      setCopy('copied');
    } catch {
      setCopy({ url });
    }
  }
  return (
    <div class="mb-2 rounded-lg bg-surface-2 p-2">
      <Show
        when={props.canEdit && draft()}
        keyed
        fallback={
          <div class="flex flex-wrap items-center gap-1">
            <Show when={props.canEdit && options()}>
              {(available) => (
                <>
                  <Show when={available().text !== undefined}>
                    <Button
                      ref={(element) => {
                        editButton = element;
                      }}
                      size="icon-md"
                      variant="ghost"
                      aria-label={t('markdownEditor.outlineEdit')}
                      tooltip={t('markdownEditor.outlineEdit')}
                      onClick={() =>
                        setDraft({ row: props.row, before: available().text })
                      }
                    >
                      <Pencil />
                    </Button>
                  </Show>
                  <Show when={available().insert}>
                    <Button
                      ref={(element) => {
                        insertButton = element;
                      }}
                      size="icon-md"
                      variant="ghost"
                      aria-label={t('markdownEditor.outlineInsert')}
                      tooltip={t('markdownEditor.outlineInsert')}
                      onClick={() => setDraft({ row: props.row })}
                    >
                      <Plus />
                    </Button>
                  </Show>
                  <Show when={available().up || available().down}>
                    <Button
                      size="icon-md"
                      variant="ghost"
                      disabled={!available().up}
                      aria-label={t('markdownEditor.outlineUp')}
                      tooltip={t('markdownEditor.outlineUp')}
                      onClick={() => move('up')}
                    >
                      <Up />
                    </Button>
                    <Button
                      size="icon-md"
                      variant="ghost"
                      disabled={!available().down}
                      aria-label={t('markdownEditor.outlineDown')}
                      tooltip={t('markdownEditor.outlineDown')}
                      onClick={() => move('down')}
                    >
                      <Down />
                    </Button>
                  </Show>
                  <Show when={available().indent || available().outdent}>
                    <Button
                      size="icon-md"
                      variant="ghost"
                      disabled={!available().outdent}
                      aria-label={t('markdownEditor.outlineOutdent')}
                      tooltip={t('markdownEditor.outlineOutdent')}
                      onClick={() => move('outdent')}
                    >
                      <Outdent />
                    </Button>
                    <Button
                      size="icon-md"
                      variant="ghost"
                      disabled={!available().indent}
                      aria-label={t('markdownEditor.outlineIndent')}
                      tooltip={t('markdownEditor.outlineIndent')}
                      onClick={() => move('indent')}
                    >
                      <Indent />
                    </Button>
                  </Show>
                </>
              )}
            </Show>
            <Show when={props.allowLinks && props.row.id}>
              <Button
                size="icon-md"
                variant="ghost"
                aria-label={t('markdownEditor.outlineCopy')}
                tooltip={t('markdownEditor.outlineCopy')}
                onClick={copyLink}
              >
                <Link />
              </Button>
              <Show when={props.canEdit && object()}>
                <Button
                  size="icon-md"
                  variant="ghost"
                  aria-label={t('markdownEditor.outlinePermalink')}
                  tooltip={t('markdownEditor.outlinePermalink')}
                  onClick={copyPermalink}
                >
                  <Permalink />
                </Button>
                <Show when={convertible()}>
                  <Button
                    size="icon-md"
                    variant="ghost"
                    aria-label={t('markdownEditor.convertToTask')}
                    tooltip={t('markdownEditor.convertToTask')}
                    onClick={convertToTask}
                  >
                    <ListChecks />
                  </Button>
                </Show>
                <Button
                  size="icon-md"
                  variant="ghost"
                  aria-label={t('markdownEditor.outlineOpenAsPage')}
                  tooltip={t('markdownEditor.outlineOpenAsPage')}
                  onClick={openAsPage}
                >
                  <ArrowSquareOut />
                </Button>
              </Show>
              <Show when={copy() === 'copied'}>
                <span class="text-xs text-ink-muted" role="status">
                  {t('common.copied')}
                </span>
              </Show>
              <Show when={copy() === 'failed'}>
                <span class="text-xs text-failure-ink" role="alert">
                  {t('markdownEditor.outlinePermalinkFailed')}
                </span>
              </Show>
              <Show when={copy()} keyed>
                {(status) =>
                  typeof status === 'object' && (
                    <Input
                      readOnly
                      aria-label={t('markdownEditor.outlineManualCopy')}
                      value={status.url}
                      onFocus={(e) => e.currentTarget.select()}
                    />
                  )
                }
              </Show>
            </Show>
            <Show when={props.canEdit && props.allowLinks && props.row.id}>
              <BlockReferenceButton row={props.row} />
              <BlockPropertiesButton row={props.row} />
              <BlockNoteEditor
                row={props.row}
                editor={props.editor}
                canEdit={props.canEdit}
              />
            </Show>
            <Show
              when={
                props.canEdit && props.allowLinks && props.row.id && movable()
              }
            >
              <Button
                size="icon-md"
                variant="ghost"
                disabled={moving() === 'busy'}
                aria-pressed={!!moving()}
                aria-label={t('markdownEditor.moveToDocument')}
                tooltip={t('markdownEditor.moveToDocument')}
                onClick={() => setMoving(moving() ? undefined : 'pick')}
              >
                <MoveTo />
              </Button>
              <Show when={moving()} keyed>
                {(state) => (
                  <div class="flex w-full flex-col gap-1">
                    <Show
                      when={state === 'pick'}
                      fallback={
                        <span class="text-xs text-ink-muted" role="status">
                          {t('markdownEditor.moveToDocumentMoving')}
                        </span>
                      }
                    >
                      <DocumentSearch
                        focusOnOpen
                        hostDocumentId={props.documentId}
                        onPick={(id) =>
                          fireAndForget(
                            moveToDocument(id),
                            'block-move-to-document'
                          )
                        }
                      />
                      <Button
                        size="sm"
                        variant="ghost"
                        class="self-start"
                        onClick={() => setMoving(undefined)}
                      >
                        {t('markdownEditor.moveToDocumentCancel')}
                      </Button>
                    </Show>
                  </div>
                )}
              </Show>
            </Show>
            <Show
              when={props.canEdit && options() && options()?.text === undefined}
            >
              <p class="w-full text-xs text-ink-muted">
                {t('markdownEditor.outlineRich')}
              </p>
            </Show>
          </div>
        }
      >
        {(active) => (
          <OutlineInput
            initial={active.before}
            label={
              active.before === undefined
                ? t('markdownEditor.outlineInsert')
                : t('markdownEditor.outlineEdit')
            }
            onCancel={cancelDraft}
            apply={(text) => {
              const row = active.row;
              const applied = applyOutlineChange(
                props.editor,
                canEdit,
                active.before === undefined
                  ? { type: 'insert', row, text }
                  : { type: 'edit', row, before: active.before, text }
              );
              if (applied) props.onClose();
              return applied;
            }}
          />
        )}
      </Show>
    </div>
  );
}

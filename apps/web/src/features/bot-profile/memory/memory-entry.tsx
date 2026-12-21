import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import PencilIcon from '@icon/system/regular/pencil-simple.svg';
import TrashIcon from '@icon/system/regular/trash.svg';
import { Button, ConfirmDialog, TextField } from '@ui';
import { createSignal, type JSX, Show } from 'solid-js';
import type { Outcome } from '../context/bot-profile-context';
import { entryText } from '../core/memory';
import { createChange } from '../primitives/lifecycle';

type Failure = Extract<Outcome, { ok: false }>;

function saveFailure({ status }: Failure): string {
  if (status === 409) return t('botProfile.memoryChanged');
  if (status === 422) return t('botProfile.memoryRejected');
  if (status === 503) return t('botProfile.memoryReviewDown');
  if (status === 400) return t('botProfile.memoryInvalid');
  return t('botProfile.saveFailed');
}

type Edit = { save(content: string): Promise<Outcome> };

/** One thing remembered, with where it came from, to edit or delete alone. */
export function MemoryEntry(props: {
  content: string;
  source: JSX.Element;
  /** What deleting it changes, for the confirmation. */
  deleteBody: string;
  /** Called as editing opens, so the change is based on what was shown then. */
  startEdit(): Edit;
  /** Called as the confirmation opens, for the same reason. */
  startRemove(): () => Promise<Outcome>;
}) {
  const change = createChange();
  const [edit, setEdit] = createSignal<Edit>();
  const [text, setText] = createSignal('');
  const [error, setError] = createSignal<string>();
  const [remove, setRemove] = createSignal<() => Promise<Outcome>>();
  let editButton: HTMLButtonElement | undefined;
  let deleteButton: HTMLButtonElement | undefined;

  const openEditor = () => {
    setText(props.content);
    setError(undefined);
    setEdit(props.startEdit());
  };
  const closeEditor = () => {
    setEdit(undefined);
    queueMicrotask(() => editButton?.focus());
  };
  const save = async (current: Edit) => {
    const content = entryText(text());
    if (!content) return;
    const outcome = await change.run(() => current.save(content));
    if (!outcome) return;
    if (outcome.ok) closeEditor();
    else setError(saveFailure(outcome));
  };
  const confirmRemove = async () => {
    const run = remove();
    if (!run) return;
    const outcome = await change.run(run);
    if (!outcome) return;
    setRemove(undefined);
    if (outcome.ok) return;
    setError(
      outcome.status === 409
        ? t('botProfile.memoryDeleteChanged')
        : t('botProfile.memoryDeleteFailed')
    );
  };

  return (
    <li class="grid min-w-0 gap-2 px-4 py-3" data-memory-entry="">
      <Show
        when={edit()}
        fallback={
          <div class="flex min-w-0 items-start gap-3">
            <div class="grid min-w-0 flex-1 gap-0.5">
              <p class="text-sm break-words text-ink">{props.content}</p>
              <div class="text-xs text-ink-muted">{props.source}</div>
            </div>
            <div class="flex shrink-0 items-center">
              <Button
                ref={(element: HTMLButtonElement) => {
                  editButton = element;
                }}
                variant="ghost"
                size="icon-sm"
                aria-label={t('botProfile.memoryEdit', {
                  entry: props.content,
                })}
                onClick={openEditor}
              >
                <PencilIcon class="size-3.5 touch:size-6 shrink-0 pointer-events-none" />
              </Button>
              <Button
                ref={(element: HTMLButtonElement) => {
                  deleteButton = element;
                }}
                variant="ghost"
                size="icon-sm"
                aria-label={t('botProfile.memoryDelete', {
                  entry: props.content,
                })}
                onClick={() => {
                  setError(undefined);
                  setRemove(() => props.startRemove());
                }}
              >
                <TrashIcon class="size-3.5 touch:size-6 shrink-0 pointer-events-none" />
              </Button>
            </div>
          </div>
        }
      >
        {(current) => (
          <form
            class="grid min-w-0 gap-2"
            onSubmit={(event) => {
              event.preventDefault();
              fireAndForget(save(current()), 'bot-profile');
            }}
          >
            <TextField
              value={text()}
              onChange={setText}
              disabled={change.pending()}
            >
              <TextField.Label class="sr-only">
                {t('botProfile.memoryText')}
              </TextField.Label>
              <TextField.TextArea
                autoResize
                ref={(element: HTMLTextAreaElement) =>
                  queueMicrotask(() => element.focus())
                }
                onKeyDown={(event: KeyboardEvent) => {
                  if (event.key !== 'Escape') return;
                  event.stopPropagation();
                  closeEditor();
                }}
              />
            </TextField>
            <div class="flex flex-wrap gap-2">
              <Button
                type="submit"
                size="sm"
                variant="primary"
                disabled={change.pending() || !entryText(text())}
              >
                {change.pending()
                  ? t('botProfile.saving')
                  : t('botProfile.save')}
              </Button>
              <Button
                type="button"
                size="sm"
                variant="ghost"
                disabled={change.pending()}
                onClick={closeEditor}
              >
                {t('common.cancel')}
              </Button>
            </div>
          </form>
        )}
      </Show>
      <Show when={error()}>
        <p role="alert" class="text-sm text-failure">
          {error()}
        </p>
      </Show>
      <ConfirmDialog
        open={!!remove()}
        onOpenChange={(open) => !open && setRemove(undefined)}
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          deleteButton?.focus();
        }}
        title={t('botProfile.memoryDeleteTitle')}
        tone="danger"
        confirmLabel={t('botProfile.delete')}
        cancelLabel={t('common.cancel')}
        pending={change.pending()}
        onConfirm={() => fireAndForget(confirmRemove(), 'bot-profile')}
      >
        <p class="break-words">{props.content}</p>
        <p>{props.deleteBody}</p>
      </ConfirmDialog>
    </li>
  );
}

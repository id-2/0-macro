import { t } from '@app/lib/i18n';
import CaretRightIcon from '@icon/system/regular/caret-right.svg';
import NoteIcon from '@icon/system/regular/note.svg';
import XIcon from '@icon/system/regular/x.svg';
import { Button, cn } from '@ui';
import { Index, Show } from 'solid-js';
import {
  orderNotes,
  type ReviewNote,
  sendableNotes,
} from '../core/review-notes';

const LIST_ID = 'review-notes-dock-list';

function noteLines(note: ReviewNote): string {
  const version = (side: ReviewNote['side']) =>
    t(
      side === 'additions' ? 'changesView.newVersion' : 'changesView.oldVersion'
    );
  if (note.startSide && note.startSide !== note.side) {
    return t('changesView.reviewNoteLinesAcrossVersions', {
      start: note.lineNumber,
      end: note.endLineNumber,
      startVersion: version(note.startSide),
      endVersion: version(note.side),
    });
  }
  if (note.endLineNumber > note.lineNumber) {
    return t('changesView.reviewNoteLinesRange', {
      start: note.lineNumber,
      end: note.endLineNumber,
      version: version(note.side),
    });
  }
  return t('changesView.reviewNoteLinesSingle', {
    line: note.lineNumber,
    version: version(note.side),
  });
}

/** The composer-dock chip for notes that have not gone to the agent yet. */
export function ReviewNotesChip(props: {
  notes: readonly ReviewNote[];
  expanded: boolean;
  disabled?: boolean;
  onToggleExpanded: () => void;
  onUpdate: (id: string, text: string) => void;
  onRemove: (id: string) => void;
  onSend: () => void;
  onOpenNote?: (note: ReviewNote) => void;
}) {
  const notes = () => orderNotes(props.notes);
  const count = () => notes().length;
  const canSend = () => !props.disabled && sendableNotes(notes()).length > 0;
  return (
    <div
      class="flex flex-col rounded-[10px] bg-selected text-xs text-ink-muted shadow-[inset_0_0_0_1px_color-mix(in_oklch,var(--color-accent)_30%,transparent)]"
      role="group"
      aria-label={t('changesView.queuedReviewNotes')}
    >
      <div class="flex items-center gap-2 px-2.5 py-1.5">
        <button
          type="button"
          class="flex min-w-0 flex-1 items-center gap-2 text-left"
          aria-expanded={props.expanded}
          aria-controls={LIST_ID}
          title={
            props.expanded
              ? t('changesView.hideQueuedNotes')
              : t('changesView.showQueuedNotes')
          }
          onClick={() => props.onToggleExpanded()}
        >
          <CaretRightIcon
            class={cn(
              'size-3 shrink-0 transition-transform duration-100 motion-reduce:transition-none',
              props.expanded && 'rotate-90'
            )}
          />
          <NoteIcon class="size-3.5 shrink-0" />
          <span class="min-w-0 flex-1">
            {t('changesView.queuedNoteCount', { count: count() })}
          </span>
        </button>
        <Button
          variant="ghost"
          size="xs"
          class="h-6 px-2 text-[11.5px] text-ink"
          disabled={!canSend()}
          onClick={() => props.onSend()}
        >
          Send to agent
        </Button>
      </div>
      <Show when={props.expanded}>
        <ul
          id={LIST_ID}
          class="flex max-h-60 flex-col gap-2 overflow-y-auto border-t border-edge-muted px-2.5 py-2"
        >
          <Index each={notes()}>
            {(note) => (
              <li class="flex flex-col gap-1">
                <div class="flex items-center gap-1.5">
                  <Show
                    when={props.onOpenNote}
                    fallback={
                      <span class="min-w-0 flex-1 truncate font-mono text-[11px] text-ink-placeholder">
                        {note().path} · {noteLines(note())}
                      </span>
                    }
                  >
                    <button
                      type="button"
                      class="min-w-0 flex-1 truncate text-left font-mono text-[11px] text-ink-placeholder hover:text-ink"
                      title={t('changesView.showFileInChanges', {
                        path: note().path,
                      })}
                      onClick={() => props.onOpenNote?.(note())}
                    >
                      {note().path} · {noteLines(note())}
                    </button>
                  </Show>
                  <Button
                    variant="ghost"
                    size="icon-xs"
                    tooltip={t('changesView.removeNote')}
                    onClick={() => props.onRemove(note().id)}
                  >
                    <XIcon class="size-3 touch:size-6 shrink-0 pointer-events-none" />
                  </Button>
                </div>
                <textarea
                  class="min-h-13 w-full resize-y rounded-md border border-edge bg-input px-2 py-1.5 font-sans text-xs text-ink outline-none placeholder:text-ink-placeholder focus:border-input-focus"
                  aria-label={t('changesView.reviewNoteOnPath', {
                    path: note().path,
                    lines: noteLines(note()),
                  })}
                  value={note().text}
                  onInput={(event) =>
                    props.onUpdate(note().id, event.currentTarget.value)
                  }
                />
              </li>
            )}
          </Index>
        </ul>
      </Show>
    </div>
  );
}

import type { CalendarEvent } from '@app/features/calendar/types';
import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import TrashIcon from '@icon/system/regular/trash.svg';
import XIcon from '@icon/system/regular/x.svg';
import type { CalendarShare } from '@service-email/calendar-sharing';
import { Button, Dialog, Panel } from '@ui';
import { createEffect, createSignal, Show } from 'solid-js';
import {
  useCreateSharedCalendarEventMutation,
  useDeleteSharedCalendarEventMutation,
  useUpdateSharedCalendarEventMutation,
} from './queries';

export type SharedEventDialogTarget =
  | { mode: 'create'; share: CalendarShare }
  | { mode: 'edit'; shareId: string; event: CalendarEvent };

function toLocalDateInput(date: Date): string {
  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, '0');
  const day = String(date.getDate()).padStart(2, '0');
  return `${year}-${month}-${day}`;
}

function toLocalTimeInput(date: Date): string {
  const hours = String(date.getHours()).padStart(2, '0');
  const minutes = String(date.getMinutes()).padStart(2, '0');
  return `${hours}:${minutes}`;
}

function nextWholeHour(base = new Date()): { start: Date; end: Date } {
  const start = new Date(base);
  start.setMinutes(0, 0, 0);
  start.setHours(start.getHours() + 1);
  const end = new Date(start.getTime() + 60 * 60 * 1000);
  return { start, end };
}

export function SharedEventEditorDialog(props: {
  target: SharedEventDialogTarget | null;
  onClose: () => void;
}) {
  const createMutation = useCreateSharedCalendarEventMutation();
  const updateMutation = useUpdateSharedCalendarEventMutation();
  const deleteMutation = useDeleteSharedCalendarEventMutation();

  const [title, setTitle] = createSignal('');
  const [dateStr, setDateStr] = createSignal('');
  const [startTime, setStartTime] = createSignal('10:00');
  const [endTime, setEndTime] = createSignal('11:00');
  const [location, setLocation] = createSignal('');
  const [description, setDescription] = createSignal('');

  const isReadOnly = () => {
    const target = props.target;
    if (!target) return true;
    if (target.mode === 'create') return target.share.role !== 'edit';
    return !target.event.sharedCalendar?.canEdit;
  };

  createEffect(() => {
    const target = props.target;
    if (!target) return;
    if (target.mode === 'create') {
      const { start, end } = nextWholeHour();
      setTitle('');
      setDateStr(toLocalDateInput(start));
      setStartTime(toLocalTimeInput(start));
      setEndTime(toLocalTimeInput(end));
      setLocation('');
      setDescription('');
    } else {
      const startDate = new Date(target.event.start);
      const endDate = new Date(target.event.end);
      setTitle(target.event.title);
      if (!Number.isNaN(startDate.getTime())) {
        setDateStr(toLocalDateInput(startDate));
        setStartTime(toLocalTimeInput(startDate));
      }
      if (!Number.isNaN(endDate.getTime())) {
        setEndTime(toLocalTimeInput(endDate));
      }
      setLocation(target.event.location ?? '');
      setDescription(target.event.description ?? '');
    }
  });

  const busy = () =>
    createMutation.isPending ||
    updateMutation.isPending ||
    deleteMutation.isPending;

  const handleSubmit = (event: SubmitEvent) => {
    event.preventDefault();
    const target = props.target;
    if (!target || isReadOnly() || busy()) return;
    const trimmedTitle = title().trim();
    if (!trimmedTitle) return;

    const startsAt = new Date(`${dateStr()}T${startTime()}:00`);
    const endsAt = new Date(`${dateStr()}T${endTime()}:00`);
    if (
      Number.isNaN(startsAt.getTime()) ||
      Number.isNaN(endsAt.getTime()) ||
      endsAt <= startsAt
    ) {
      toast.failure(t('calendar.sharedEventInvalidRange'));
      return;
    }

    const timeZone = Intl.DateTimeFormat().resolvedOptions().timeZone;
    const payload = {
      title: trimmedTitle,
      location: location().trim() || undefined,
      description: description().trim() || undefined,
      time: {
        kind: 'timed' as const,
        startsAt: startsAt.toISOString(),
        endsAt: endsAt.toISOString(),
        timeZone,
      },
    };

    if (target.mode === 'create') {
      createMutation.mutate(
        { shareId: target.share.id, input: payload },
        {
          onSuccess: () => {
            toast.success(t('calendar.sharedEventCreated'));
            props.onClose();
          },
          onError: () => toast.failure(t('calendar.shareActionFailed')),
        }
      );
    } else {
      updateMutation.mutate(
        {
          shareId: target.shareId,
          eventId: target.event.eventId,
          input: payload,
        },
        {
          onSuccess: () => {
            toast.success(t('calendar.sharedEventUpdated'));
            props.onClose();
          },
          onError: () => toast.failure(t('calendar.shareActionFailed')),
        }
      );
    }
  };

  const handleDelete = () => {
    const target = props.target;
    if (!target || target.mode !== 'edit' || isReadOnly() || busy()) return;
    deleteMutation.mutate(
      { shareId: target.shareId, eventId: target.event.eventId },
      {
        onSuccess: () => {
          toast.success(t('calendar.sharedEventDeleted'));
          props.onClose();
        },
        onError: () => toast.failure(t('calendar.shareActionFailed')),
      }
    );
  };

  const dialogTitle = () => {
    const target = props.target;
    if (!target) return '';
    if (target.mode === 'create') {
      return t('calendar.sharedEventCreateTitle', {
        calendar: target.share.calendarName,
      });
    }
    return isReadOnly()
      ? target.event.title
      : t('calendar.sharedEventEditTitle');
  };

  return (
    <Dialog
      open={props.target !== null}
      onOpenChange={(open) => {
        if (!open && !busy()) props.onClose();
      }}
      position="center"
      class="w-full max-w-md"
    >
      <Panel depth={2} class="rounded-xl overflow-hidden">
        <Panel.Header class="flex items-center justify-between gap-2 px-5 py-3.5 border-b border-edge">
          <Dialog.Title class="text-sm font-semibold text-ink truncate">
            {dialogTitle()}
          </Dialog.Title>
          <Button
            type="button"
            variant="ghost"
            size="icon-sm"
            aria-label={t('common.close')}
            onClick={props.onClose}
          >
            <XIcon class="size-4" />
          </Button>
        </Panel.Header>

        <Panel.Body class="p-5">
          <form onSubmit={handleSubmit} class="flex flex-col gap-3.5">
            <label class="flex flex-col gap-1 text-xs font-medium text-ink-muted">
              <span>{t('calendar.sharedEventTitleLabel')}</span>
              <input
                type="text"
                required
                disabled={isReadOnly()}
                value={title()}
                onInput={(e) => setTitle(e.currentTarget.value)}
                placeholder={t('calendar.sharedEventTitlePlaceholder')}
                class="h-9 rounded-lg border border-edge bg-surface px-3 text-sm text-ink disabled:opacity-70"
              />
            </label>

            <div class="grid grid-cols-3 gap-2">
              <label class="flex flex-col gap-1 text-xs font-medium text-ink-muted">
                <span>{t('calendar.sharedEventDateLabel')}</span>
                <input
                  type="date"
                  required
                  disabled={isReadOnly()}
                  value={dateStr()}
                  onInput={(e) => setDateStr(e.currentTarget.value)}
                  class="h-9 rounded-lg border border-edge bg-surface px-2 text-xs text-ink disabled:opacity-70"
                />
              </label>
              <label class="flex flex-col gap-1 text-xs font-medium text-ink-muted">
                <span>{t('calendar.sharedEventStartLabel')}</span>
                <input
                  type="time"
                  required
                  disabled={isReadOnly()}
                  value={startTime()}
                  onInput={(e) => setStartTime(e.currentTarget.value)}
                  class="h-9 rounded-lg border border-edge bg-surface px-2 text-xs text-ink disabled:opacity-70"
                />
              </label>
              <label class="flex flex-col gap-1 text-xs font-medium text-ink-muted">
                <span>{t('calendar.sharedEventEndLabel')}</span>
                <input
                  type="time"
                  required
                  disabled={isReadOnly()}
                  value={endTime()}
                  onInput={(e) => setEndTime(e.currentTarget.value)}
                  class="h-9 rounded-lg border border-edge bg-surface px-2 text-xs text-ink disabled:opacity-70"
                />
              </label>
            </div>

            <label class="flex flex-col gap-1 text-xs font-medium text-ink-muted">
              <span>{t('calendar.sharedEventLocationLabel')}</span>
              <input
                type="text"
                disabled={isReadOnly()}
                value={location()}
                onInput={(e) => setLocation(e.currentTarget.value)}
                class="h-9 rounded-lg border border-edge bg-surface px-3 text-sm text-ink disabled:opacity-70"
              />
            </label>

            <label class="flex flex-col gap-1 text-xs font-medium text-ink-muted">
              <span>{t('calendar.sharedEventDescriptionLabel')}</span>
              <textarea
                rows={3}
                disabled={isReadOnly()}
                value={description()}
                onInput={(e) => setDescription(e.currentTarget.value)}
                class="rounded-lg border border-edge bg-surface px-3 py-2 text-sm text-ink disabled:opacity-70 resize-none"
              />
            </label>

            <div class="flex items-center justify-between gap-2 pt-2">
              <Show
                when={props.target?.mode === 'edit' && !isReadOnly()}
                fallback={<div />}
              >
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  class="text-failure hover:text-failure"
                  disabled={busy()}
                  onClick={handleDelete}
                >
                  <TrashIcon class="size-3.5 mr-1.5" />
                  {t('common.delete')}
                </Button>
              </Show>
              <div class="flex items-center gap-2">
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  disabled={busy()}
                  onClick={props.onClose}
                >
                  {isReadOnly() ? t('common.close') : t('common.cancel')}
                </Button>
                <Show when={!isReadOnly()}>
                  <Button
                    type="submit"
                    variant="primary"
                    size="sm"
                    disabled={busy()}
                  >
                    {t('calendar.sharedEventSave')}
                  </Button>
                </Show>
              </div>
            </div>
          </form>
        </Panel.Body>
      </Panel>
    </Dialog>
  );
}

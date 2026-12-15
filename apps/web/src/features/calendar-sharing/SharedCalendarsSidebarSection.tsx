import { CollapsibleSection } from '@app/components/view-shell';
import { CalendarSwatch } from '@app/features/calendar/components/CalendarSwatch';
import { useCalendarView } from '@app/features/calendar/components/CalendarViewContext';
import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import PlusIcon from '@icon/system/regular/plus.svg';
import XIcon from '@icon/system/regular/x.svg';
import type { CalendarShare } from '@service-email/calendar-sharing';
import { Button, Checkbox } from '@ui';
import { createMemo, createSignal, For, Show } from 'solid-js';
import {
  sharedCalendarSourceId,
  useAcceptCalendarShareMutation,
  useIncomingCalendarSharesQuery,
  useRevokeCalendarShareMutation,
} from './queries';
import { roleLabel } from './ShareCalendarDialog';
import {
  type SharedEventDialogTarget,
  SharedEventEditorDialog,
} from './SharedEventEditorDialog';

export function SharedCalendarsSidebarSection() {
  const calendarView = useCalendarView();
  const incomingQuery = useIncomingCalendarSharesQuery();
  const acceptMutation = useAcceptCalendarShareMutation();
  const revokeMutation = useRevokeCalendarShareMutation();

  const [open, setOpen] = createSignal(true);
  const [editorTarget, setEditorTarget] =
    createSignal<SharedEventDialogTarget | null>(null);

  const pendingShares = createMemo(() =>
    (incomingQuery.data ?? []).filter((share) => share.status === 'pending')
  );
  const acceptedShares = createMemo(() =>
    (incomingQuery.data ?? []).filter((share) => share.status === 'accepted')
  );
  const hasAny = () =>
    pendingShares().length > 0 || acceptedShares().length > 0;

  const handleAccept = (share: CalendarShare) => {
    acceptMutation.mutate(share.id, {
      onSuccess: () => {
        calendarView.setSourceVisibility(
          sharedCalendarSourceId(share.id),
          true
        );
        toast.success(
          t('calendar.shareAddedToRoxToast', { name: share.calendarName })
        );
      },
      onError: () => toast.failure(t('calendar.shareActionFailed')),
    });
  };

  const handleRemove = (share: CalendarShare) => {
    revokeMutation.mutate(share.id, {
      onSuccess: () => toast.success(t('calendar.shareRemovedToast')),
      onError: () => toast.failure(t('calendar.shareActionFailed')),
    });
  };

  return (
    <>
      <Show when={hasAny()}>
        <CollapsibleSection.Root
          sectionId="shared-calendars"
          sectionLabel={t('calendar.sharedCalendarsSection')}
          open={open()}
          onOpenChange={setOpen}
        >
          <CollapsibleSection.Header>
            <CollapsibleSection.Trigger class="min-w-0 flex-1">
              <span class="min-w-0 truncate">
                {t('calendar.sharedCalendarsSection')}
              </span>
              <Show when={pendingShares().length > 0}>
                <span class="ml-1.5 rounded-full bg-accent/15 px-1.5 py-0.5 text-xxs font-medium text-accent">
                  {pendingShares().length}
                </span>
              </Show>
              <CollapsibleSection.Indicator />
            </CollapsibleSection.Trigger>
          </CollapsibleSection.Header>

          <CollapsibleSection.Content>
            <div class="flex flex-col gap-1.5 px-(--sidebar-item-inset) pb-1">
              <For each={pendingShares()}>
                {(share) => (
                  <div class="rounded-lg border border-edge bg-surface p-2.5 flex flex-col gap-2">
                    <div class="flex items-start justify-between gap-2">
                      <div class="min-w-0">
                        <div class="truncate text-xs font-medium text-ink">
                          {share.calendarName}
                        </div>
                        <div class="truncate text-xxs text-ink-muted">
                          {share.ownerEmail ?? share.ownerUserId} ·{' '}
                          {roleLabel(share.role)}
                        </div>
                      </div>
                      <button
                        type="button"
                        aria-label={t('calendar.shareDeclineInvite')}
                        class="text-ink-muted hover:text-ink p-0.5 rounded"
                        disabled={revokeMutation.isPending}
                        onClick={() => handleRemove(share)}
                      >
                        <XIcon class="size-3.5" />
                      </button>
                    </div>
                    <Button
                      type="button"
                      variant="primary"
                      size="sm"
                      class="w-full"
                      disabled={acceptMutation.isPending}
                      onClick={() => handleAccept(share)}
                    >
                      {t('calendar.shareAddToRox')}
                    </Button>
                  </div>
                )}
              </For>

              <For each={acceptedShares()}>
                {(share) => {
                  const sourceId = sharedCalendarSourceId(share.id);
                  const visible = () => calendarView.isSourceVisible(sourceId);
                  return (
                    <div class="group flex items-center gap-1 rounded-lg px-1 py-1 hover:bg-hover">
                      <Checkbox
                        size="md"
                        checked={visible()}
                        onChange={(checked) =>
                          calendarView.setSourceVisibility(sourceId, checked)
                        }
                        class="flex min-w-0 flex-1 items-center gap-2.5 text-sm text-ink"
                      >
                        <Checkbox.Control />
                        <CalendarSwatch
                          color={share.calendarColor ?? '#6366f1'}
                        />
                        <div class="min-w-0 flex-1">
                          <Checkbox.Label class="block truncate text-xs font-medium text-ink">
                            {share.calendarName}
                          </Checkbox.Label>
                          <div class="truncate text-xxs text-ink-muted">
                            {share.ownerEmail ?? share.ownerUserId} ·{' '}
                            {roleLabel(share.role)}
                          </div>
                        </div>
                      </Checkbox>
                      <Show when={share.role === 'edit'}>
                        <Button
                          type="button"
                          variant="ghost"
                          size="icon-sm"
                          aria-label={t('calendar.sharedEventCreateButton')}
                          tooltip={{
                            content: t('calendar.sharedEventCreateButton'),
                          }}
                          onClick={() =>
                            setEditorTarget({ mode: 'create', share })
                          }
                        >
                          <PlusIcon class="size-3.5" />
                        </Button>
                      </Show>
                      <Button
                        type="button"
                        variant="ghost"
                        size="icon-sm"
                        class="opacity-70 group-hover:opacity-100"
                        aria-label={t('calendar.shareLeaveCalendar')}
                        tooltip={{ content: t('calendar.shareLeaveCalendar') }}
                        disabled={revokeMutation.isPending}
                        onClick={() => handleRemove(share)}
                      >
                        <XIcon class="size-3.5" />
                      </Button>
                    </div>
                  );
                }}
              </For>
            </div>
          </CollapsibleSection.Content>
        </CollapsibleSection.Root>
      </Show>

      <SharedEventEditorDialog
        target={editorTarget()}
        onClose={() => setEditorTarget(null)}
      />
    </>
  );
}

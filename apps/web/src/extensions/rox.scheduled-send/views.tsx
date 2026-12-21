// SolidJS views for `rox.scheduled-send` using @rox-one/extension-sdk/ui.

import type { ComponentProps, SlotProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  ConfirmDialog,
  CountBadge,
  DatePicker,
  EmptyStatePanel,
  Input,
  Panel,
  Select,
  toast,
  useHostTranslate,
} from '@rox-one/extension-sdk/ui';
import { createEffect, createMemo, createSignal, For, Show } from 'solid-js';
import {
  defaultFutureDate,
  loadScheduledQueue,
  type ScheduledMessage,
  saveScheduledQueue,
  scheduleMessage,
  setScheduledStatus,
  type TimezoneMode,
  updateScheduledMessage,
} from './model';

interface PendingAction {
  readonly kind: 'cancel' | 'send_now';
  readonly item: ScheduledMessage;
}

export function ScheduleSendMenuSlot(props: SlotProps<'composer-send-menu'>) {
  const t = useHostTranslate(props.host);
  const handleOpen = () => {
    void props.host.ui.open('queue-panel');
  };
  return (
    <Button
      size="xs"
      variant="ghost"
      onClick={handleOpen}
      data-testid="schedule-send-menu-item"
      data-conversation={props.props.conversation}
    >
      {t('slot_send_menu_title')}
    </Button>
  );
}

export function ScheduledQueuePanel(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  const [queue, setQueue] = createSignal<ScheduledMessage[]>([]);
  const [body, setBody] = createSignal('');
  const [datePart, setDatePart] = createSignal(defaultFutureDate(Date.now()));
  const [timePart, setTimePart] = createSignal('09:00');
  const [timezoneMode, setTimezoneMode] = createSignal<TimezoneMode>('utc');
  const [editingId, setEditingId] = createSignal<string | null>(null);
  const [feedback, setFeedback] = createSignal('');
  const [confirmTarget, setConfirmTarget] = createSignal<PendingAction | null>(
    null
  );

  const tzOptions = createMemo(() => [
    { value: 'utc', label: t('tz_utc') },
    { value: 'local', label: t('tz_local') },
  ]);

  let mutationEpoch = 0;

  const hydrate = async () => {
    const epoch = mutationEpoch;
    const loaded = await loadScheduledQueue(props.host);
    if (!props.host.context.signal.aborted && epoch === mutationEpoch) {
      setQueue(loaded);
    }
  };

  createEffect(() => {
    void hydrate();
  });

  const persist = async (next: ScheduledMessage[]) => {
    mutationEpoch += 1;
    setQueue(next);
    await saveScheduledQueue(props.host, next);
  };

  const pendingCount = createMemo(
    () => queue().filter((item) => item.status === 'pending').length
  );

  const resetForm = () => {
    setBody('');
    setDatePart(defaultFutureDate(Date.now()));
    setTimePart('09:00');
    setTimezoneMode('utc');
    setEditingId(null);
  };

  const handleSubmit = async () => {
    const nowMs = Date.now();
    const editId = editingId();
    if (editId) {
      const result = updateScheduledMessage(
        queue(),
        editId,
        {
          body: body(),
          datePart: datePart(),
          timePart: timePart(),
          timezoneMode: timezoneMode(),
        },
        nowMs
      );
      if (!result.ok) {
        setFeedback(t(result.reasonKey));
        return;
      }
      await persist(result.queue);
      resetForm();
      setFeedback(t('status_updated'));
      return;
    }

    const result = scheduleMessage(
      queue(),
      {
        conversationId: props.target?.id ?? 'default',
        body: body(),
        datePart: datePart(),
        timePart: timePart(),
        timezoneMode: timezoneMode(),
      },
      nowMs
    );
    if (!result.ok) {
      setFeedback(t(result.reasonKey));
      return;
    }
    await persist(result.queue);
    resetForm();
    setFeedback(t('status_scheduled', { time: result.item.scheduledForIso }));
    toast.success(t('status_scheduled', { time: result.item.scheduledForIso }));
  };

  const handleStartEdit = (item: ScheduledMessage) => {
    setEditingId(item.id);
    setBody(item.body);
    setDatePart(item.datePart);
    setTimePart(item.timePart);
    setTimezoneMode(item.timezoneMode);
    setFeedback('');
  };

  const handleConfirmedAction = async () => {
    const action = confirmTarget();
    setConfirmTarget(null);
    if (!action) return;
    const nextStatus = action.kind === 'cancel' ? 'cancelled' : 'sent';
    await persist(setScheduledStatus(queue(), action.item.id, nextStatus));
    setFeedback(
      action.kind === 'cancel' ? t('status_cancelled') : t('status_sent_now')
    );
  };

  return (
    <Panel
      class="flex h-full flex-col gap-3 p-3"
      data-testid="scheduled-queue-panel"
    >
      <Panel.Header class="flex items-center justify-between gap-2">
        <div class="flex items-center gap-2">
          <h3 class="text-sm font-semibold text-ink">
            {t('panel_queue_title')}
          </h3>
          <CountBadge count={pendingCount()} variant="neutral" />
        </div>
      </Panel.Header>

      <Panel.Body class="flex min-h-0 flex-1 flex-col gap-3 overflow-auto">
        <Card variant="outlined" data-testid="scheduled-form">
          <Card.Body class="flex flex-col gap-2 p-3">
            <Input
              size="sm"
              aria-label={t('aria_message_body')}
              placeholder={t('placeholder_message_body')}
              value={body()}
              onInput={(
                event: InputEvent & { currentTarget: HTMLInputElement }
              ) => setBody(event.currentTarget.value)}
            />
            <div class="flex flex-wrap items-center gap-2">
              <DatePicker
                value={datePart()}
                onChange={(value: string) => setDatePart(value)}
                aria-label={t('aria_date_picker')}
                size="sm"
              />
              <Input
                size="sm"
                aria-label={t('aria_time_input')}
                placeholder="09:00"
                value={timePart()}
                onInput={(
                  event: InputEvent & { currentTarget: HTMLInputElement }
                ) => setTimePart(event.currentTarget.value)}
              />
              <Select
                options={tzOptions()}
                optionValue="value"
                optionTextValue="label"
                aria-label={t('aria_timezone_select')}
                value={
                  tzOptions().find((opt) => opt.value === timezoneMode()) ??
                  tzOptions()[0]
                }
                onChange={(opt: { value: string; label: string } | null) => {
                  if (opt && (opt.value === 'utc' || opt.value === 'local')) {
                    setTimezoneMode(opt.value);
                  }
                }}
              >
                <Select.Trigger class="h-7 w-28 text-xs">
                  <Select.Value>
                    {(state?: {
                      selectedOption?: () => { value: string; label: string };
                    }) => state?.selectedOption?.()?.label}
                  </Select.Value>
                  <Select.Icon />
                </Select.Trigger>
                <Select.Content>
                  <Select.Listbox />
                </Select.Content>
              </Select>
            </div>
            <div class="flex flex-wrap items-center gap-2">
              <Button
                size="xs"
                variant="primary"
                onClick={() => {
                  void handleSubmit();
                }}
              >
                {editingId() ? t('action_save_edit') : t('action_schedule')}
              </Button>
              <Show when={editingId()}>
                <Button size="xs" variant="ghost" onClick={resetForm}>
                  {t('action_discard_edit')}
                </Button>
              </Show>
            </div>
            <Show when={feedback()}>
              <div
                class="text-xs text-ink-muted"
                role="status"
                data-testid="scheduled-feedback"
              >
                {feedback()}
              </div>
            </Show>
          </Card.Body>
        </Card>

        <Show
          when={queue().length > 0}
          fallback={
            <EmptyStatePanel centered title={t('empty_title')}>
              <p class="text-xs text-ink-muted">{t('empty_body')}</p>
            </EmptyStatePanel>
          }
        >
          <div class="flex flex-col gap-2" data-testid="scheduled-list">
            <For each={queue()}>
              {(item) => (
                <Card
                  variant="outlined"
                  class="border-edge-muted bg-panel"
                  data-testid={`scheduled-item-${item.id}`}
                >
                  <Card.Body class="flex flex-col gap-1.5 p-2.5">
                    <div class="flex flex-wrap items-center justify-between gap-2">
                      <div class="flex items-center gap-2">
                        <Badge variant="outline" size="xs">
                          {t(`status_${item.status}`)}
                        </Badge>
                        <span class="text-xs text-ink-muted">
                          {item.scheduledForIso}
                        </span>
                      </div>
                      <Show when={item.status === 'pending'}>
                        <div class="flex items-center gap-1">
                          <Button
                            size="xs"
                            variant="ghost"
                            onClick={() => handleStartEdit(item)}
                          >
                            {t('action_edit')}
                          </Button>
                          <Button
                            size="xs"
                            variant="outline"
                            onClick={() =>
                              setConfirmTarget({ kind: 'send_now', item })
                            }
                          >
                            {t('action_send_now')}
                          </Button>
                          <Button
                            size="xs"
                            variant="ghost"
                            onClick={() =>
                              setConfirmTarget({ kind: 'cancel', item })
                            }
                          >
                            {t('action_cancel')}
                          </Button>
                        </div>
                      </Show>
                    </div>
                    <p class="text-xs text-ink">{item.body}</p>
                  </Card.Body>
                </Card>
              )}
            </For>
          </div>
        </Show>

        <ConfirmDialog
          open={confirmTarget() !== null}
          onOpenChange={(open: boolean) => {
            if (!open) setConfirmTarget(null);
          }}
          tone={confirmTarget()?.kind === 'cancel' ? 'danger' : 'default'}
          title={
            confirmTarget()?.kind === 'cancel'
              ? t('confirm_cancel_title')
              : t('confirm_send_now_title')
          }
          body={
            confirmTarget()?.kind === 'cancel'
              ? t('confirm_cancel_body')
              : t('confirm_send_now_body')
          }
          confirmLabel={
            confirmTarget()?.kind === 'cancel'
              ? t('action_confirm_cancel')
              : t('action_confirm_send_now')
          }
          cancelLabel={t('action_keep')}
          onConfirm={() => {
            void handleConfirmedAction();
          }}
        />
      </Panel.Body>
    </Panel>
  );
}

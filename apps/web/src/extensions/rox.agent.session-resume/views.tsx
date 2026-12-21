// SolidJS UI contributions for `rox.agent.session-resume`.

import type { ChatCardProps, ComponentProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  Checkbox,
  EmptyStatePanel,
  ProgressPill,
  Select,
  Slider,
  Tabs,
  useHostSetting,
} from '@rox-one/extension-sdk/ui';
import { createResource, createSignal, For, onCleanup, Show } from 'solid-js';
import {
  cancelSessionMarker,
  confirmResume,
  DEFAULT_QUEUE_CONTROL,
  dismissResume,
  formatWaitDuration,
  isValidConcurrency,
  loadMarkers,
  loadQueueControl,
  pauseSessionMarker,
  type QueueControlState,
  type ResumeStatus,
  type ResumeStatusResult,
  retryNowMarker,
  saveQueueControl,
} from './model';
import { subscribeRefresh } from './refresh';

interface SelectOption<T extends string> {
  readonly value: T;
  readonly label: string;
}

type QueueFilter = 'all' | 'awaiting' | 'queued' | 'waiting' | 'failed';

function statusBadgeVariant(
  status: ResumeStatus
): 'success' | 'accent' | 'secondary' | 'outline' {
  if (status === 'resumed') return 'success';
  if (status === 'resuming' || status === 'queued') return 'accent';
  if (
    status === 'awaiting-decision' ||
    status === 'failed' ||
    status === 'backoff' ||
    status === 'quota-wait'
  ) {
    return 'outline';
  }
  return 'secondary';
}

function statusBadgeClass(status: ResumeStatus): string | undefined {
  if (
    status === 'awaiting-decision' ||
    status === 'backoff' ||
    status === 'quota-wait'
  ) {
    return 'border-warning/40 bg-warning-bg text-warning';
  }
  if (status === 'failed') {
    return 'border-failure/40 bg-failure-bg text-failure';
  }
  return undefined;
}

export function RecoveryCard(props: ChatCardProps<ResumeStatusResult>) {
  const items = () => props.result?.items ?? [];
  const pending = () =>
    items().filter((item) => item.status === 'awaiting-decision');
  const [selected, setSelected] = createSignal<Record<string, boolean>>({});
  const [busy, setBusy] = createSignal(false);

  const isSelected = (sid: string) => selected()[sid] ?? true;

  const setItemSelected = (sid: string, checked: boolean) => {
    setSelected((prev) => ({ ...prev, [sid]: checked }));
  };

  const onContinue = async () => {
    if (busy()) return;
    setBusy(true);
    try {
      const toResume = pending()
        .filter((i) => isSelected(i.sessionId))
        .map((i) => i.sessionId);
      const toDismiss = pending()
        .filter((i) => !isSelected(i.sessionId))
        .map((i) => i.sessionId);
      await confirmResume(props.host, toResume);
      await dismissResume(props.host, toDismiss);
      props.host.ui.toast('ui_resume_confirmed');
    } finally {
      setBusy(false);
    }
  };

  const onDismissAll = async () => {
    if (busy()) return;
    setBusy(true);
    try {
      await dismissResume(
        props.host,
        pending().map((i) => i.sessionId)
      );
      props.host.ui.toast('ui_resume_dismissed');
    } finally {
      setBusy(false);
    }
  };

  const onRetryNow = async (sid: string) => {
    if (busy()) return;
    setBusy(true);
    try {
      await retryNowMarker(props.host, sid);
      props.host.ui.toast('ui_item_retried');
    } finally {
      setBusy(false);
    }
  };

  const onPauseItem = async (sid: string) => {
    if (busy()) return;
    setBusy(true);
    try {
      await pauseSessionMarker(props.host, sid);
      props.host.ui.toast('ui_item_paused');
    } finally {
      setBusy(false);
    }
  };

  const onCancelItem = async (sid: string) => {
    if (busy()) return;
    setBusy(true);
    try {
      await cancelSessionMarker(props.host, sid);
      props.host.ui.toast('ui_item_cancelled');
    } finally {
      setBusy(false);
    }
  };

  const now = () => Date.now();

  return (
    <section
      data-testid="session-resume-card"
      aria-label={props.host.ui.t('aria_recovery_card')}
    >
      <Card variant="outlined">
        <Card.Header>
          <div class="flex items-center justify-between gap-2">
            <Card.Title>{props.host.ui.t('ui_card_title')}</Card.Title>
            <Badge variant="secondary" size="xs">
              {String(items().length)}
            </Badge>
          </div>
        </Card.Header>
        <Card.Body class="flex flex-col gap-2">
          <Show
            when={items().length > 0}
            fallback={
              <p class="text-xs text-ink-muted">
                {props.host.ui.t('ui_no_interrupted')}
              </p>
            }
          >
            <ul class="flex flex-col gap-2">
              <For each={items()}>
                {(item) => (
                  <li data-testid={`resume-item-${item.sessionId}`}>
                    <Card variant="filled">
                      <Card.Body class="flex flex-wrap items-center justify-between gap-2 py-2">
                        <div class="flex min-w-0 items-center gap-2">
                          <Show when={item.status === 'awaiting-decision'}>
                            <Checkbox
                              size="sm"
                              checked={isSelected(item.sessionId)}
                              aria-label={props.host.ui.t(
                                'aria_select_session',
                                { title: item.title }
                              )}
                              onChange={(checked: boolean) =>
                                setItemSelected(item.sessionId, checked)
                              }
                            >
                              <Checkbox.Control />
                            </Checkbox>
                          </Show>
                          <div class="flex min-w-0 flex-col gap-0.5">
                            <span class="truncate text-sm text-ink">
                              {item.title}
                            </span>
                            <div class="flex flex-wrap items-center gap-1.5">
                              <Badge
                                variant={statusBadgeVariant(item.status)}
                                size="xs"
                                class={statusBadgeClass(item.status)}
                              >
                                {props.host.ui.t(`ui_status_${item.status}`)}
                              </Badge>
                              <span class="text-xs text-ink-muted">
                                {props.host.ui.t('ui_attempts_count', {
                                  count: item.attempts,
                                })}
                              </span>
                              <Show when={item.quotaLimited}>
                                <Badge
                                  variant="outline"
                                  size="xs"
                                  class="border-warning/40 bg-warning-bg text-warning"
                                >
                                  {props.host.ui.t('ui_quota_badge')}
                                </Badge>
                              </Show>
                              <Show when={item.nextRetryAtMs}>
                                {(nextMs) => (
                                  <span class="text-xs text-ink-muted">
                                    {props.host.ui.t('ui_next_retry_in', {
                                      wait: formatWaitDuration(nextMs(), now()),
                                    })}
                                  </span>
                                )}
                              </Show>
                            </div>
                          </div>
                        </div>
                        <Show
                          when={
                            item.status === 'backoff' ||
                            item.status === 'quota-wait' ||
                            item.status === 'failed' ||
                            item.status === 'paused' ||
                            item.status === 'queued'
                          }
                        >
                          <div class="flex items-center gap-1.5">
                            <Show
                              when={
                                item.status === 'backoff' ||
                                item.status === 'quota-wait' ||
                                item.status === 'failed' ||
                                item.status === 'paused'
                              }
                            >
                              <Button
                                variant="secondary"
                                size="xs"
                                disabled={busy()}
                                onClick={() => onRetryNow(item.sessionId)}
                              >
                                {props.host.ui.t('ui_retry_now')}
                              </Button>
                            </Show>
                            <Show when={item.status !== 'paused'}>
                              <Button
                                variant="ghost"
                                size="xs"
                                disabled={busy()}
                                onClick={() => onPauseItem(item.sessionId)}
                              >
                                {props.host.ui.t('ui_pause_item')}
                              </Button>
                            </Show>
                            <Button
                              variant="danger-ghost"
                              size="xs"
                              disabled={busy()}
                              onClick={() => onCancelItem(item.sessionId)}
                            >
                              {props.host.ui.t('ui_cancel_item')}
                            </Button>
                          </div>
                        </Show>
                      </Card.Body>
                    </Card>
                  </li>
                )}
              </For>
            </ul>
          </Show>
        </Card.Body>
        <Show when={pending().length > 0}>
          <Card.Footer class="justify-end">
            <Button
              variant="ghost"
              size="sm"
              disabled={busy()}
              data-testid="resume-dismiss-btn"
              aria-label={props.host.ui.t('aria_dismiss_all')}
              onClick={onDismissAll}
            >
              {props.host.ui.t('ui_card_dismiss')}
            </Button>
            <Button
              variant="primary"
              size="sm"
              disabled={busy()}
              data-testid="resume-continue-btn"
              aria-label={props.host.ui.t('aria_continue_selected')}
              onClick={onContinue}
            >
              {props.host.ui.t('ui_card_continue')}
            </Button>
          </Card.Footer>
        </Show>
      </Card>
    </section>
  );
}

export function RecoveryPanel(props: ComponentProps) {
  const [filter, setFilter] = createSignal<QueueFilter>('all');
  const [busy, setBusy] = createSignal(false);
  const [control, setControl] = createSignal<QueueControlState>({
    ...DEFAULT_QUEUE_CONTROL,
  });

  const [markers, { refetch: refetchMarkers }] = createResource(() =>
    loadMarkers(props.host)
  );
  const [, { refetch: refetchControl }] = createResource(async () => {
    const next = await loadQueueControl(props.host);
    setControl(next);
    return next;
  });

  const unsub = subscribeRefresh(async () => {
    await Promise.all([refetchMarkers(), refetchControl()]);
  });
  onCleanup(unsub);

  const allItems = () => markers() ?? [];
  const filteredItems = () => {
    const f = filter();
    return allItems().filter((item) => {
      if (f === 'all') return true;
      if (f === 'awaiting') return item.status === 'awaiting-decision';
      if (f === 'queued') {
        return item.status === 'queued' || item.status === 'resuming';
      }
      if (f === 'waiting') {
        return (
          item.status === 'backoff' ||
          item.status === 'quota-wait' ||
          item.status === 'paused'
        );
      }
      return item.status === 'failed' || item.status === 'cancelled';
    });
  };

  const doneCount = () =>
    allItems().filter((i) => i.status === 'resumed' || i.status === 'cancelled')
      .length;

  const updateControl = async (patch: Partial<QueueControlState>) => {
    setBusy(true);
    try {
      const next = await saveQueueControl(props.host, patch);
      setControl(next);
      props.host.ui.toast('ui_queue_state_saved');
    } finally {
      setBusy(false);
    }
  };

  const runAction = async (fn: () => Promise<void>, toastKey: string) => {
    setBusy(true);
    try {
      await fn();
      await refetchMarkers();
      props.host.ui.toast(toastKey);
    } finally {
      setBusy(false);
    }
  };

  const now = () => Date.now();
  const quotaActive = () =>
    control().quotaResetAtMs !== null &&
    (control().quotaResetAtMs ?? 0) > now();

  return (
    <section
      data-testid="session-resume-panel"
      aria-label={props.host.ui.t('aria_recovery_panel')}
      class="flex flex-col gap-3 p-3"
    >
      <header class="flex flex-wrap items-center justify-between gap-2">
        <div class="flex flex-wrap items-center gap-2">
          <h2 class="text-base font-semibold text-ink">
            {props.host.ui.t('panel_recovery')}
          </h2>
          <Badge
            variant={control().paused ? 'outline' : 'success'}
            size="xs"
            class={
              control().paused
                ? 'border-warning/40 bg-warning-bg text-warning'
                : undefined
            }
          >
            {control().paused
              ? props.host.ui.t('ui_queue_paused')
              : props.host.ui.t('ui_queue_active')}
          </Badge>
          <Show when={allItems().length > 0}>
            <ProgressPill
              value={doneCount()}
              max={allItems().length}
              label={props.host.ui.t('ui_progress_label', {
                done: doneCount(),
                total: allItems().length,
              })}
            />
          </Show>
        </div>
        <div
          class="flex flex-wrap items-center gap-1.5"
          aria-label={props.host.ui.t('aria_queue_controls')}
        >
          <Button
            variant={control().paused ? 'primary' : 'secondary'}
            size="xs"
            disabled={busy()}
            data-testid="resume-queue-toggle-btn"
            onClick={() => void updateControl({ paused: !control().paused })}
          >
            {control().paused
              ? props.host.ui.t('ui_resume_queue')
              : props.host.ui.t('ui_pause_queue')}
          </Button>
          <Button
            variant="ghost"
            size="xs"
            disabled={busy()}
            onClick={() => void refetchMarkers()}
          >
            {props.host.ui.t('ui_refresh')}
          </Button>
        </div>
      </header>

      <Show when={quotaActive()}>
        <Card variant="outlined" class="border-warning/40 bg-warning-bg">
          <Card.Body class="flex flex-wrap items-center justify-between gap-2 py-2 text-xs text-warning">
            <span>{props.host.ui.t('ui_quota_cooldown')}</span>
            <span>
              {props.host.ui.t('ui_next_retry_in', {
                wait: formatWaitDuration(control().quotaResetAtMs ?? 0, now()),
              })}
            </span>
          </Card.Body>
        </Card>
      </Show>

      <Tabs
        aria-label={props.host.ui.t('panel_recovery')}
        size="sm"
        value={filter()}
        onChange={(next: QueueFilter) => setFilter(next)}
        options={[
          {
            value: 'all',
            label: props.host.ui.t('ui_filter_all'),
            count: allItems().length,
          },
          {
            value: 'awaiting',
            label: props.host.ui.t('ui_filter_awaiting'),
          },
          {
            value: 'queued',
            label: props.host.ui.t('ui_filter_queued'),
          },
          {
            value: 'waiting',
            label: props.host.ui.t('ui_filter_waiting'),
          },
          {
            value: 'failed',
            label: props.host.ui.t('ui_filter_failed'),
          },
        ]}
      />

      <Show
        when={filteredItems().length > 0}
        fallback={
          <EmptyStatePanel
            centered
            class="py-6"
            description={props.host.ui.t('ui_no_interrupted')}
          />
        }
      >
        <ul class="flex flex-col gap-2">
          <For each={filteredItems()}>
            {(item) => (
              <li data-testid={`queue-item-${item.sessionId}`}>
                <Card variant="filled">
                  <Card.Body class="flex flex-wrap items-center justify-between gap-2 py-2.5">
                    <div class="flex min-w-0 flex-col gap-1">
                      <span class="truncate text-sm font-medium text-ink">
                        {item.title}
                      </span>
                      <div class="flex flex-wrap items-center gap-1.5">
                        <Badge
                          variant={statusBadgeVariant(item.status)}
                          size="xs"
                          class={statusBadgeClass(item.status)}
                        >
                          {props.host.ui.t(`ui_status_${item.status}`)}
                        </Badge>
                        <span class="text-xs text-ink-muted">
                          {props.host.ui.t('ui_attempts_count', {
                            count: item.attempts,
                          })}
                        </span>
                        <Show when={item.quotaLimited}>
                          <Badge
                            variant="outline"
                            size="xs"
                            class="border-warning/40 bg-warning-bg text-warning"
                          >
                            {props.host.ui.t('ui_quota_badge')}
                          </Badge>
                        </Show>
                        <Show when={item.nextRetryAtMs}>
                          {(nextMs) => (
                            <span class="text-xs text-ink-muted">
                              {props.host.ui.t('ui_next_retry_in', {
                                wait: formatWaitDuration(nextMs(), now()),
                              })}
                            </span>
                          )}
                        </Show>
                      </div>
                      <Show when={item.errorDetail}>
                        {(detail) => (
                          <span class="text-xs text-failure">{detail()}</span>
                        )}
                      </Show>
                    </div>
                    <div class="flex items-center gap-1.5">
                      <Show when={item.status === 'awaiting-decision'}>
                        <Button
                          variant="primary"
                          size="xs"
                          disabled={busy()}
                          onClick={() =>
                            void runAction(
                              () => confirmResume(props.host, [item.sessionId]),
                              'ui_resume_confirmed'
                            )
                          }
                        >
                          {props.host.ui.t('ui_card_continue')}
                        </Button>
                      </Show>
                      <Show
                        when={
                          item.status === 'backoff' ||
                          item.status === 'quota-wait' ||
                          item.status === 'failed' ||
                          item.status === 'paused'
                        }
                      >
                        <Button
                          variant="secondary"
                          size="xs"
                          disabled={busy()}
                          onClick={() =>
                            void runAction(
                              () => retryNowMarker(props.host, item.sessionId),
                              'ui_item_retried'
                            )
                          }
                        >
                          {props.host.ui.t('ui_retry_now')}
                        </Button>
                      </Show>
                      <Show
                        when={
                          item.status !== 'paused' &&
                          item.status !== 'cancelled' &&
                          item.status !== 'resumed'
                        }
                      >
                        <Button
                          variant="ghost"
                          size="xs"
                          disabled={busy()}
                          onClick={() =>
                            void runAction(
                              () =>
                                pauseSessionMarker(props.host, item.sessionId),
                              'ui_item_paused'
                            )
                          }
                        >
                          {props.host.ui.t('ui_pause_item')}
                        </Button>
                      </Show>
                      <Show
                        when={
                          item.status !== 'cancelled' &&
                          item.status !== 'resumed'
                        }
                      >
                        <Button
                          variant="danger-ghost"
                          size="xs"
                          disabled={busy()}
                          onClick={() =>
                            void runAction(
                              () =>
                                cancelSessionMarker(props.host, item.sessionId),
                              'ui_item_cancelled'
                            )
                          }
                        >
                          {props.host.ui.t('ui_cancel_item')}
                        </Button>
                      </Show>
                    </div>
                  </Card.Body>
                </Card>
              </li>
            )}
          </For>
        </ul>
      </Show>

      <Card
        variant="outlined"
        aria-label={props.host.ui.t('aria_backoff_controls')}
      >
        <Card.Header class="py-2.5">
          <Card.Title>{props.host.ui.t('ui_backoff_heading')}</Card.Title>
        </Card.Header>
        <Card.Body class="flex flex-col gap-3 py-2.5">
          <Slider
            minValue={5}
            maxValue={60}
            step={5}
            value={[Math.round(control().baseBackoffMs / 1000)]}
            onChange={(vals: number[]) => {
              const sec = vals[0];
              if (sec !== undefined) {
                void updateControl({ baseBackoffMs: sec * 1000 });
              }
            }}
          >
            <div class="flex items-center justify-between text-xs text-ink-muted">
              <Slider.Label>
                {props.host.ui.t('ui_base_backoff_label')}
              </Slider.Label>
              <Slider.ValueLabel />
            </div>
            <Slider.Track>
              <Slider.Fill />
              <Slider.Thumb>
                <Slider.Input />
              </Slider.Thumb>
            </Slider.Track>
          </Slider>

          <Slider
            minValue={60}
            maxValue={600}
            step={30}
            value={[Math.round(control().maxBackoffMs / 1000)]}
            onChange={(vals: number[]) => {
              const sec = vals[0];
              if (sec !== undefined) {
                void updateControl({ maxBackoffMs: sec * 1000 });
              }
            }}
          >
            <div class="flex items-center justify-between text-xs text-ink-muted">
              <Slider.Label>
                {props.host.ui.t('ui_max_backoff_label')}
              </Slider.Label>
              <Slider.ValueLabel />
            </div>
            <Slider.Track>
              <Slider.Fill />
              <Slider.Thumb>
                <Slider.Input />
              </Slider.Thumb>
            </Slider.Track>
          </Slider>
        </Card.Body>
      </Card>
    </section>
  );
}

export function SettingsPage(props: ComponentProps) {
  const policy = useHostSetting<string>(props.host, 'policy', 'resume');
  const repeatPolicy = useHostSetting<string>(
    props.host,
    'repeat-policy',
    'ask'
  );
  const concurrency = useHostSetting<number>(props.host, 'concurrency', 2);
  const selectionLimit = useHostSetting<number>(
    props.host,
    'selection-limit',
    10
  );

  const policyOptions = (): SelectOption<string>[] => [
    { value: 'resume', label: props.host.ui.t('setting_policy_resume') },
    { value: 'ask', label: props.host.ui.t('setting_policy_ask') },
    { value: 'off', label: props.host.ui.t('setting_policy_off') },
  ];

  const repeatOptions = (): SelectOption<string>[] => [
    { value: 'ask', label: props.host.ui.t('setting_repeat-policy_ask') },
    { value: 'off', label: props.host.ui.t('setting_repeat-policy_off') },
  ];

  return (
    <section
      data-testid="session-resume-settings"
      aria-label={props.host.ui.t('aria_settings_page')}
    >
      <Card variant="outlined">
        <Card.Header>
          <Card.Title>{props.host.ui.t('panel_settings')}</Card.Title>
          <Card.Description>
            {props.host.ui.t('help_overview')}
          </Card.Description>
        </Card.Header>
        <Card.Body class="flex flex-col gap-3">
          <div class="flex flex-col gap-1">
            <span class="text-xs font-medium text-ink">
              {props.host.ui.t('setting_policy_label')}
            </span>
            <Select<SelectOption<string>>
              options={policyOptions()}
              optionValue="value"
              optionTextValue="label"
              value={policyOptions().find((o) => o.value === policy.value())}
              onChange={(opt: SelectOption<string> | null) => {
                if (opt) void policy.set(opt.value);
              }}
              aria-label={props.host.ui.t('setting_policy_label')}
            >
              <Select.Trigger>
                <Select.Value<SelectOption<string>>>
                  {(state: {
                    selectedOption: () => SelectOption<string> | undefined;
                  }) => state.selectedOption()?.label ?? policy.value()}
                </Select.Value>
                <Select.Icon />
              </Select.Trigger>
              <Select.Content portalScope="local">
                <Select.Listbox />
              </Select.Content>
            </Select>
          </div>

          <div class="flex flex-col gap-1">
            <span class="text-xs font-medium text-ink">
              {props.host.ui.t('setting_repeat-policy_label')}
            </span>
            <Select<SelectOption<string>>
              options={repeatOptions()}
              optionValue="value"
              optionTextValue="label"
              value={repeatOptions().find(
                (o) => o.value === repeatPolicy.value()
              )}
              onChange={(opt: SelectOption<string> | null) => {
                if (opt) void repeatPolicy.set(opt.value);
              }}
              aria-label={props.host.ui.t('setting_repeat-policy_label')}
            >
              <Select.Trigger>
                <Select.Value<SelectOption<string>>>
                  {(state: {
                    selectedOption: () => SelectOption<string> | undefined;
                  }) => state.selectedOption()?.label ?? repeatPolicy.value()}
                </Select.Value>
                <Select.Icon />
              </Select.Trigger>
              <Select.Content portalScope="local">
                <Select.Listbox />
              </Select.Content>
            </Select>
          </div>

          <Slider
            minValue={1}
            maxValue={4}
            step={1}
            value={[Math.max(1, Math.min(4, concurrency.value()))]}
            onChange={(vals: number[]) => {
              const next = vals[0];
              if (next !== undefined) void concurrency.set(next);
            }}
          >
            <div class="flex items-center justify-between text-xs text-ink-muted">
              <Slider.Label>
                {props.host.ui.t('setting_concurrency_label')}
              </Slider.Label>
              <Slider.ValueLabel />
            </div>
            <Slider.Track>
              <Slider.Fill />
              <Slider.Thumb>
                <Slider.Input />
              </Slider.Thumb>
            </Slider.Track>
          </Slider>

          <Slider
            minValue={1}
            maxValue={50}
            step={1}
            value={[Math.max(1, Math.min(50, selectionLimit.value()))]}
            onChange={(vals: number[]) => {
              const next = vals[0];
              if (next !== undefined) void selectionLimit.set(next);
            }}
          >
            <div class="flex items-center justify-between text-xs text-ink-muted">
              <Slider.Label>
                {props.host.ui.t('setting_selection-limit_label')}
              </Slider.Label>
              <Slider.ValueLabel />
            </div>
            <Slider.Track>
              <Slider.Fill />
              <Slider.Thumb>
                <Slider.Input />
              </Slider.Thumb>
            </Slider.Track>
          </Slider>

          <Show when={!isValidConcurrency(concurrency.value())}>
            <p role="alert" class="text-xs text-failure">
              {props.host.ui.t('diag_concurrency_invalid')}
            </p>
          </Show>
        </Card.Body>
      </Card>
    </section>
  );
}

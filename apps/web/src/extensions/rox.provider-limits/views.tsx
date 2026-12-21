// SolidJS UI contributions for `rox.provider-limits` (B10):
// rail panel with ProgressRing/ProgressPill per-provider gauges, additive
// `sidebar-footer-disclosure` and `thread-header-row` quota pills, and settings page.

import type { ComponentProps, SlotProps } from '@rox-one/extension-sdk';
import { getExtensionUiKit } from '@rox-one/extension-sdk/ui';
import {
  createMemo,
  createResource,
  createSignal,
  For,
  type JSX,
  Show,
} from 'solid-js';
import {
  type CollectorKind,
  DEFAULT_COLLECTOR_SPECS,
  isValidSecretRef,
  loadReadings,
  type ProviderReading,
  pickDisplayWindow,
  summarizeReadings,
  type WindowKind,
} from './model';

interface SelectOption {
  readonly value: WindowKind;
  readonly label: string;
}

function levelBadgeClass(level: ProviderReading['level']): string | undefined {
  if (level === 'critical')
    return 'border-failure/40 bg-failure/10 text-failure-ink';
  if (level === 'warn')
    return 'border-warning/40 bg-warning/10 text-warning-ink';
  return undefined;
}

function collectorKindKey(kind: CollectorKind): string {
  switch (kind) {
    case 'runtime':
      return 'label_collector_runtime';
    case 'api-balance':
      return 'label_collector_api';
    case 'header-rate-limit':
      return 'label_collector_headers';
    default:
      return 'label_collector_manual';
  }
}

function ProviderRow(props: {
  host: ComponentProps['host'];
  reading: ProviderReading;
  windowKind: WindowKind;
}): JSX.Element {
  const { Badge, Card, ProgressPill, ProgressRing } = getExtensionUiKit();
  const win = () => pickDisplayWindow(props.reading, props.windowKind);
  const remaining = () => win()?.remainingPercent ?? null;
  const used = () => win()?.usedPercent ?? null;
  const updatedText = () =>
    props.reading.lastUpdatedAt ?? props.host.ui.t('value_never');
  const ringFraction = () => {
    const u = used();
    if (u === null) return null;
    return Math.max(0, Math.min(1, u / 100));
  };

  return (
    <li
      data-testid={`provider-row-${props.reading.provider}`}
      data-level={props.reading.level}
    >
      <Card
        variant="outlined"
        class={
          props.reading.level === 'critical'
            ? 'border-failure/40 bg-failure/10'
            : props.reading.level === 'warn'
              ? 'border-warning/40 bg-warning/10'
              : undefined
        }
      >
        <Card.Body class="flex flex-col gap-2 p-2.5 text-xs">
          <div class="flex items-center justify-between gap-2">
            <div class="flex min-w-0 items-center gap-2">
              <ProgressRing size="md" fraction={ringFraction()} />
              <span class="truncate font-medium text-ink">
                {props.reading.provider}
              </span>
            </div>
            <Show
              when={remaining() !== null}
              fallback={
                <Badge
                  variant="outline"
                  size="xs"
                  data-testid={`provider-remaining-${props.reading.provider}`}
                >
                  {props.host.ui.t('value_unknown')}
                </Badge>
              }
            >
              <ProgressPill
                value={used() ?? Math.max(0, 100 - (remaining() as number))}
                max={100}
                label={props.host.ui.t('value_left', {
                  percent: remaining() as number,
                })}
                size="xs"
                data-testid={`provider-remaining-${props.reading.provider}`}
              />
            </Show>
          </div>

          <div class="flex flex-wrap items-center gap-1.5 text-ink-muted">
            <Badge
              variant={props.reading.level === 'normal' ? 'success' : 'outline'}
              size="xs"
              class={levelBadgeClass(props.reading.level)}
            >
              {props.host.ui.t(`level_${props.reading.level}`)}
            </Badge>
            <Badge
              variant="secondary"
              size="xs"
              data-testid={`provider-source-${props.reading.provider}`}
            >
              {props.host.ui.t('value_source', {
                source: props.reading.source,
              })}
            </Badge>
            <Show when={win()?.resetsAt}>
              {(resets) => (
                <span data-testid={`provider-reset-${props.reading.provider}`}>
                  {props.host.ui.t('value_resets', { time: resets() })}
                </span>
              )}
            </Show>
            <span data-testid={`provider-updated-${props.reading.provider}`}>
              {props.host.ui.t('value_last_update', { time: updatedText() })}
            </span>
          </div>

          <Show when={props.reading.errorCode}>
            {(code) => (
              <p
                class="text-failure-ink"
                role="alert"
                data-testid={`provider-error-${props.reading.provider}`}
              >
                {props.host.ui.t(code())}
              </p>
            )}
          </Show>
        </Card.Body>
      </Card>
    </li>
  );
}

export function LimitsPanel(props: ComponentProps): JSX.Element {
  const { Badge, Button, Card, CountBadge, EmptyStatePanel, Panel, Tabs } =
    getExtensionUiKit();
  const [readings, { refetch }] = createResource(() =>
    loadReadings(props.host)
  );
  const initialWindow = () =>
    (props.host.settings.get<string>('compact-window') as WindowKind) ??
    'weekly';
  const [selectedWindow, setSelectedWindow] = createSignal<WindowKind>(
    initialWindow()
  );

  const summary = createMemo(() => summarizeReadings(readings() ?? []));
  const configuredProviders = createMemo(
    () => new Set((readings() ?? []).map((r) => r.provider))
  );

  const windowOptions = createMemo(() => [
    { value: 'weekly' as const, label: props.host.ui.t('window_weekly') },
    {
      value: 'five-hour' as const,
      label: props.host.ui.t('window_five_hour'),
    },
    { value: 'daily' as const, label: props.host.ui.t('window_daily') },
    { value: 'custom' as const, label: props.host.ui.t('window_custom') },
  ]);

  const handleRefresh = async () => {
    await props.host.storage.set('meta/last-refresh-requested', {
      at: Date.now(),
    });
    await refetch();
    props.host.ui.toast('ui_refresh_done');
  };

  return (
    <Panel
      class="text-sm text-ink"
      data-testid="provider-limits-panel"
      aria-label={props.host.ui.t('aria_limits_panel')}
    >
      <Panel.Body scroll class="flex flex-col gap-3 p-3">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div class="flex items-center gap-2">
            <span class="text-xs font-medium text-ink">
              {props.host.ui.t('panel_limits')}
            </span>
            <CountBadge count={summary().total} variant="neutral" />
          </div>
          <Button
            type="button"
            variant="outline"
            size="xs"
            data-testid="provider-limits-refresh"
            onClick={() => {
              void handleRefresh();
            }}
          >
            {props.host.ui.t('action_refresh')}
          </Button>
        </div>

        <Tabs
          aria-label={props.host.ui.t('aria_window_tabs')}
          variant="grouped"
          size="xs"
          options={windowOptions()}
          value={selectedWindow()}
          onChange={(next: WindowKind) => setSelectedWindow(next)}
        />

        <Show when={summary().total > 0}>
          <div class="flex flex-wrap gap-1.5 text-xs">
            <Show when={summary().normal > 0}>
              <Badge variant="success" size="xs">
                {props.host.ui.t('label_summary_ok', {
                  count: summary().normal,
                })}
              </Badge>
            </Show>
            <Show when={summary().warn > 0}>
              <Badge
                variant="outline"
                size="xs"
                class="border-warning/40 bg-warning/10 text-warning-ink"
              >
                {props.host.ui.t('label_summary_warn', {
                  count: summary().warn,
                })}
              </Badge>
            </Show>
            <Show when={summary().critical > 0}>
              <Badge
                variant="outline"
                size="xs"
                class="border-failure/40 bg-failure/10 text-failure-ink"
              >
                {props.host.ui.t('label_summary_critical', {
                  count: summary().critical,
                })}
              </Badge>
            </Show>
            <Show when={summary().unknown > 0}>
              <Badge variant="outline" size="xs">
                {props.host.ui.t('label_summary_unknown', {
                  count: summary().unknown,
                })}
              </Badge>
            </Show>
          </div>
        </Show>

        <Show
          when={(readings()?.length ?? 0) > 0}
          fallback={
            <EmptyStatePanel
              centered
              title={props.host.ui.t('panel_limits')}
              description={props.host.ui.t('ui_no_providers')}
            />
          }
        >
          <ul class="flex flex-col gap-2">
            <For each={readings()}>
              {(reading) => (
                <ProviderRow
                  host={props.host}
                  reading={reading}
                  windowKind={selectedWindow()}
                />
              )}
            </For>
          </ul>
        </Show>

        <Card variant="outlined" data-testid="provider-limits-collectors">
          <Card.Header class="pb-1">
            <Card.Title class="text-xs font-medium text-ink">
              {props.host.ui.t('label_collectors')}
            </Card.Title>
          </Card.Header>
          <Card.Body class="flex flex-col gap-1 p-2.5 pt-0 text-xs">
            <For each={DEFAULT_COLLECTOR_SPECS}>
              {(spec) => (
                <div class="flex items-center justify-between gap-2 text-ink-muted">
                  <span class="font-medium text-ink">{spec.provider}</span>
                  <div class="flex items-center gap-1.5">
                    <span>{props.host.ui.t(collectorKindKey(spec.kind))}</span>
                    <Badge
                      variant={
                        configuredProviders().has(spec.provider)
                          ? 'success'
                          : 'outline'
                      }
                      size="xs"
                    >
                      {configuredProviders().has(spec.provider)
                        ? props.host.ui.t('label_configured')
                        : props.host.ui.t('label_not_configured')}
                    </Badge>
                  </div>
                </div>
              )}
            </For>
          </Card.Body>
        </Card>
      </Panel.Body>
    </Panel>
  );
}

/** Additive `sidebar-footer-disclosure` quota pill (never averages providers). */
export function LimitsFooterDisclosure(
  props: SlotProps<'sidebar-footer-disclosure'>
): JSX.Element {
  const { Badge, Button, ProgressRing } = getExtensionUiKit();
  const [readings] = createResource(() => loadReadings(props.host));
  const summary = createMemo(() => summarizeReadings(readings() ?? []));
  const preferredWindow = () =>
    (props.host.settings.get<string>('compact-window') as WindowKind) ??
    'weekly';

  return (
    <div
      class="flex flex-wrap items-center gap-1.5 text-xs"
      data-testid="provider-limits-footer-disclosure"
      aria-label={props.host.ui.t('aria_footer_quota')}
    >
      <Button
        type="button"
        variant="ghost"
        size="xs"
        onClick={() => {
          void props.host.ui.open('limits-strip');
        }}
      >
        <span>
          {props.host.ui.t('ui_footer_quota_label', {
            count: summary().total,
          })}
        </span>
        <Show when={summary().critical > 0}>
          <Badge
            variant="outline"
            size="xs"
            class="border-failure/40 bg-failure/10 text-failure-ink"
          >
            {props.host.ui.t('label_summary_critical', {
              count: summary().critical,
            })}
          </Badge>
        </Show>
        <Show when={summary().critical === 0 && summary().warn > 0}>
          <Badge
            variant="outline"
            size="xs"
            class="border-warning/40 bg-warning/10 text-warning-ink"
          >
            {props.host.ui.t('label_summary_warn', { count: summary().warn })}
          </Badge>
        </Show>
      </Button>
      <For each={(readings() ?? []).slice(0, 3)}>
        {(reading) => {
          const win = () => pickDisplayWindow(reading, preferredWindow());
          const used = () => win()?.usedPercent ?? null;
          return (
            <ProgressRing
              size="sm"
              fraction={
                used() === null ? null : Math.min(1, (used() as number) / 100)
              }
            />
          );
        }}
      </For>
    </div>
  );
}

/** Additive `thread-header-row` quota pill strip showing individual providers. */
export function LimitsHeaderPill(
  props: SlotProps<'thread-header-row'>
): JSX.Element {
  const { Badge, ProgressPill } = getExtensionUiKit();
  const [readings] = createResource(() => loadReadings(props.host));
  const preferredWindow = () =>
    (props.host.settings.get<string>('compact-window') as WindowKind) ??
    'weekly';

  return (
    <Show when={(readings()?.length ?? 0) > 0}>
      <div
        class="flex flex-wrap items-center gap-1.5 text-xs"
        data-testid="provider-limits-header-pill"
        aria-label={props.host.ui.t('aria_header_quota')}
      >
        <For each={(readings() ?? []).slice(0, 3)}>
          {(reading) => {
            const win = () => pickDisplayWindow(reading, preferredWindow());
            const rem = () => win()?.remainingPercent ?? null;
            return (
              <Show
                when={rem() !== null}
                fallback={
                  <Badge variant="outline" size="xs">
                    {reading.provider}: {props.host.ui.t('value_unknown')}
                  </Badge>
                }
              >
                <ProgressPill
                  value={win()?.usedPercent ?? 100 - (rem() as number)}
                  max={100}
                  label={`${reading.provider} ${props.host.ui.t('value_left', { percent: rem() as number })}`}
                  size="xs"
                />
              </Show>
            );
          }}
        </For>
      </div>
    </Show>
  );
}

export function SettingsPage(props: ComponentProps): JSX.Element {
  const { Button, Card, Input, Select } = getExtensionUiKit();
  const [compactWindow, setCompactWindow] = createSignal<WindowKind>(
    (props.host.settings.get<string>('compact-window') as WindowKind) ??
      'weekly'
  );
  const [warnAt, setWarnAt] = createSignal(
    String(props.host.settings.get<number>('warn-at-percent') ?? 80)
  );
  const [secretRef, setSecretRef] = createSignal(
    String(props.host.settings.get('deepseek-secret-ref') ?? '')
  );
  const [budgetUsd, setBudgetUsd] = createSignal(
    String(props.host.settings.get<number>('deepseek-budget-usd') ?? 0)
  );

  const windowOptions: SelectOption[] = [
    { value: 'weekly', label: props.host.ui.t('window_weekly') },
    { value: 'five-hour', label: props.host.ui.t('window_five_hour') },
  ];

  const handleSave = async () => {
    const threshold = Math.max(50, Math.min(95, Number(warnAt()) || 80));
    const budget = Math.max(0, Number(budgetUsd()) || 0);
    await props.host.settings.set('compact-window', compactWindow());
    await props.host.settings.set('warn-at-percent', threshold);
    await props.host.settings.set('deepseek-budget-usd', budget);
    if (isValidSecretRef(secretRef())) {
      await props.host.settings.set('deepseek-secret-ref', secretRef().trim());
    }
    props.host.ui.toast('toast_settings_saved');
  };

  return (
    <section
      class="flex flex-col gap-3 text-sm text-ink"
      data-testid="provider-limits-settings"
    >
      <h3 class="font-medium text-ink">{props.host.ui.t('panel_settings')}</h3>
      <p class="text-xs text-ink-muted">
        {props.host.ui.t('setting_deepseek_ref_help')}
      </p>

      <Card variant="outlined">
        <Card.Body class="flex flex-col gap-2.5 p-3 text-xs">
          <div class="flex flex-col gap-1">
            <span class="text-ink-muted">
              {props.host.ui.t('setting_compact_window_label')}
            </span>
            <Select<SelectOption>
              options={windowOptions}
              optionValue="value"
              optionTextValue="label"
              value={
                windowOptions.find((o) => o.value === compactWindow()) ??
                windowOptions[0]
              }
              onChange={(opt: SelectOption | null) => {
                if (opt) setCompactWindow(opt.value);
              }}
              aria-label={props.host.ui.t('setting_compact_window_label')}
              itemComponent={(itemProps: {
                item: { rawValue: SelectOption };
              }) => (
                <Select.Item item={itemProps.item}>
                  <Select.ItemLabel>
                    {itemProps.item.rawValue.label}
                  </Select.ItemLabel>
                  <Select.ItemIndicator />
                </Select.Item>
              )}
            >
              <Select.Trigger class="h-7 text-xs">
                <Select.Value<SelectOption>>
                  {(state: {
                    selectedOption: () => SelectOption | undefined;
                  }) => state.selectedOption()?.label ?? ''}
                </Select.Value>
                <Select.Icon />
              </Select.Trigger>
              <Select.Content>
                <Select.Listbox />
              </Select.Content>
            </Select>
          </div>

          <div class="grid grid-cols-2 gap-2">
            <div class="flex flex-col gap-1">
              <span class="text-ink-muted">
                {props.host.ui.t('setting_warn_at_label')}
              </span>
              <Input
                type="number"
                size="sm"
                aria-label={props.host.ui.t('setting_warn_at_label')}
                value={warnAt()}
                onInput={(e: InputEvent) =>
                  setWarnAt((e.currentTarget as HTMLInputElement).value)
                }
              />
            </div>
            <div class="flex flex-col gap-1">
              <span class="text-ink-muted">
                {props.host.ui.t('setting_deepseek_budget_label')}
              </span>
              <Input
                type="number"
                size="sm"
                aria-label={props.host.ui.t('setting_deepseek_budget_label')}
                value={budgetUsd()}
                onInput={(e: InputEvent) =>
                  setBudgetUsd((e.currentTarget as HTMLInputElement).value)
                }
              />
            </div>
          </div>

          <div class="flex flex-col gap-1">
            <span class="text-ink-muted">
              {props.host.ui.t('setting_deepseek_ref_label')}
            </span>
            <Input
              type="text"
              size="sm"
              placeholder="secret_ref:deepseek-main"
              aria-label={props.host.ui.t('setting_deepseek_ref_label')}
              value={secretRef()}
              onInput={(e: InputEvent) =>
                setSecretRef((e.currentTarget as HTMLInputElement).value)
              }
            />
          </div>

          <Show when={!isValidSecretRef(secretRef())}>
            <p
              class="text-xs text-failure-ink"
              role="alert"
              data-testid="invalid-secret-ref-warning"
            >
              {props.host.ui.t('diag_raw_secret_rejected')}
            </p>
          </Show>

          <div class="flex justify-end">
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={!isValidSecretRef(secretRef())}
              onClick={() => {
                void handleSave();
              }}
            >
              {props.host.ui.t('action_save_settings')}
            </Button>
          </div>
        </Card.Body>
      </Card>
    </section>
  );
}

// SolidJS views for `rox.work-cost` (B18): side panel, chat card,
// additive `thread-header-row` spend chip slot, `composerSource` banner helper,
// and interactive settings page on `@rox-one/extension-sdk/ui`.

import type {
  ChatCardProps,
  ComponentProps,
  ComposerSourceRequest,
  ComposerSourceRow,
  Host,
  SlotProps,
} from '@rox-one/extension-sdk';
import { getExtensionUiKit } from '@rox-one/extension-sdk/ui';
import {
  createMemo,
  createResource,
  createSignal,
  For,
  type JSX,
  onCleanup,
  Show,
} from 'solid-js';
import {
  buildAttributionChartData,
  buildAttributionRows,
  buildStepChartData,
  convertCurrency,
  evaluateBudget,
  formatMoney,
  loadWorkCostReport,
  type WorkCostReportView,
} from './model';

const listeners = new Set<() => void>();
export const subscribeWorkCost = (fn: () => void) => {
  listeners.add(fn);
  return () => {
    listeners.delete(fn);
  };
};
export const notifyWorkCost = () => {
  for (const fn of listeners) fn();
};
export const clearWorkCostListeners = () => {
  listeners.clear();
};
export const workCostListenerCount = () => listeners.size;

const isReport = (v: unknown): v is WorkCostReportView =>
  typeof v === 'object' &&
  v !== null &&
  typeof (v as { pricingVersion?: unknown }).pricingVersion === 'number';

interface SelectOption {
  readonly value: string;
  readonly label: string;
}

function readNumericSetting(host: Host, key: string, fallback: number): number {
  const raw = host.settings.get(key);
  return typeof raw === 'number' && Number.isFinite(raw) ? raw : fallback;
}

function readBooleanSetting(
  host: Host,
  key: string,
  fallback: boolean
): boolean {
  const raw = host.settings.get(key);
  return typeof raw === 'boolean' ? raw : fallback;
}

function readStringSetting(host: Host, key: string, fallback: string): string {
  const raw = host.settings.get(key);
  return typeof raw === 'string' && raw.length > 0 ? raw : fallback;
}

export function WorkCostPanel(props: ComponentProps): JSX.Element {
  const {
    Badge,
    Card,
    CountBadge,
    EmptyStatePanel,
    Panel,
    ProgressPill,
    QueryChart,
  } = getExtensionUiKit();
  const sessionId = () =>
    props.target?.type === 'agent-session' ? props.target.id : undefined;
  const [report, { refetch }] = createResource(sessionId, (id) =>
    loadWorkCostReport(props.host, id)
  );
  onCleanup(
    subscribeWorkCost(async () => {
      await refetch();
    })
  );

  const displayCurrency = () =>
    readStringSetting(props.host, 'display-currency', 'usd').toUpperCase();
  const exchangeRate = () => readNumericSetting(props.host, 'exchange-rate', 1);
  const budgetCapUsd = () =>
    readNumericSetting(props.host, 'session-budget-usd', 0);
  const budgetIncludesChildren = () =>
    readBooleanSetting(props.host, 'budget-includes-children', false);
  const budgetAlertsEnabled = () =>
    readBooleanSetting(props.host, 'budget-alerts', true);
  const showCacheSplit = () =>
    readBooleanSetting(props.host, 'show-cache-split', true);

  return (
    <Panel
      class="text-sm text-ink"
      data-testid="work-cost-panel"
      aria-label={props.host.ui.t('aria_cost_panel')}
    >
      <Panel.Body scroll class="flex flex-col gap-3 p-3">
        <Show
          when={!report.error}
          fallback={
            <Card variant="outlined" class="border-failure/40 bg-failure/10">
              <Card.Body class="p-2.5 text-xs text-failure-ink" role="alert">
                {props.host.ui.t('error_permission_denied')}
              </Card.Body>
            </Card>
          }
        >
          <Show
            when={report()}
            fallback={
              <EmptyStatePanel
                centered
                title={props.host.ui.t('panel_cost')}
                description={props.host.ui.t('help_overview')}
              />
            }
          >
            {(r) => {
              const attribution = createMemo(() => buildAttributionRows(r()));
              const childRows = createMemo(() =>
                attribution().filter((row) => !row.isRoot)
              );
              const budget = createMemo(() =>
                evaluateBudget(r(), budgetCapUsd(), budgetIncludesChildren())
              );
              const converted = createMemo(() =>
                convertCurrency(
                  r().familyTotalUsd,
                  displayCurrency(),
                  exchangeRate()
                )
              );
              const stepChart = createMemo(() =>
                buildStepChartData(
                  r(),
                  props.host.ui.t('label_step_chart'),
                  (idx) => props.host.ui.t('label_step_label', { index: idx })
                )
              );
              const attrChart = createMemo(() =>
                attribution().length > 1
                  ? buildAttributionChartData(
                      attribution(),
                      r().currency,
                      props.host.ui.t('label_attribution_chart')
                    )
                  : null
              );

              return (
                <div class="flex flex-col gap-3">
                  <Card variant="filled">
                    <Card.Body class="flex flex-col gap-2 p-3 text-xs">
                      <div class="flex flex-wrap items-center justify-between gap-2">
                        <Badge variant="secondary" size="xs">
                          {props.host.ui.t('label_tariff_version', {
                            version: r().pricingVersion,
                          })}
                        </Badge>
                        <Show when={r().partial}>
                          <Badge
                            variant="outline"
                            size="xs"
                            class="border-warning/40 bg-warning/10 text-warning-ink"
                            data-testid="work-cost-unpriced"
                          >
                            {props.host.ui.t('label_partial')}
                          </Badge>
                        </Show>
                      </div>

                      <div class="grid grid-cols-2 gap-2 pt-1 tabular-nums">
                        <div class="font-medium text-ink">
                          {props.host.ui.t('label_session_total', {
                            amount: formatMoney(r().sessionTotalUsd),
                            currency: r().currency,
                          })}
                        </div>
                        <div class="font-medium text-ink">
                          {props.host.ui.t('label_family_total', {
                            amount: formatMoney(r().familyTotalUsd),
                            currency: r().currency,
                          })}
                        </div>
                      </div>

                      <Show when={converted().currency !== r().currency}>
                        <div class="text-ink-muted tabular-nums">
                          {formatMoney(converted().amount)}{' '}
                          {converted().currency} (
                          {props.host.ui.t('label_exchange_rate_hint', {
                            rate: converted().rate,
                          })}
                          )
                        </div>
                      </Show>

                      <Show when={showCacheSplit()}>
                        <div class="text-ink-muted tabular-nums">
                          {props.host.ui.t('label_cache_split', {
                            read: formatMoney(r().cacheSplit.readUsd),
                            write: formatMoney(r().cacheSplit.writeUsd),
                            currency: r().currency,
                          })}
                        </div>
                      </Show>
                    </Card.Body>
                  </Card>

                  <Show when={budget()}>
                    {(b) => (
                      <Card
                        variant="outlined"
                        class={
                          budgetAlertsEnabled() && b().alert === 'over'
                            ? 'border-failure/40 bg-failure/10'
                            : budgetAlertsEnabled() && b().alert === 'near'
                              ? 'border-warning/40 bg-warning/10'
                              : undefined
                        }
                        data-testid="work-cost-budget"
                        data-alert={b().alert}
                      >
                        <Card.Body class="flex flex-col gap-2 p-2.5 text-xs">
                          <div class="flex flex-wrap items-center justify-between gap-2">
                            <span class="font-medium text-ink">
                              {props.host.ui.t('label_budget')}
                            </span>
                            <ProgressPill
                              value={Math.min(b().spentUsd, b().capUsd)}
                              max={b().capUsd}
                              label={
                                b().alert === 'over'
                                  ? props.host.ui.t('label_budget_over', {
                                      percent: b().percent,
                                    })
                                  : b().alert === 'near'
                                    ? props.host.ui.t('label_budget_near', {
                                        percent: b().percent,
                                      })
                                    : props.host.ui.t('label_budget_ok', {
                                        percent: b().percent,
                                      })
                              }
                              size="xs"
                            />
                          </div>
                          <div class="flex flex-wrap items-center justify-between gap-2 text-ink-muted tabular-nums">
                            <span>
                              {b().includesChildren
                                ? props.host.ui.t('label_budget_scope_family')
                                : props.host.ui.t('label_budget_scope_session')}
                            </span>
                            <span>
                              {props.host.ui.t('label_budget_remaining', {
                                amount: formatMoney(b().remainingUsd),
                                currency: r().currency,
                              })}
                            </span>
                          </div>
                        </Card.Body>
                      </Card>
                    )}
                  </Show>

                  <Show when={stepChart()}>
                    {(data) => <QueryChart data={data()} />}
                  </Show>

                  <Show when={attrChart()}>
                    {(data) => <QueryChart data={data()} />}
                  </Show>

                  <Card variant="outlined" data-testid="work-cost-attribution">
                    <Card.Header class="pb-1">
                      <div class="flex items-center gap-2">
                        <Card.Title class="text-xs font-medium text-ink">
                          {props.host.ui.t('label_children')}
                        </Card.Title>
                        <CountBadge
                          count={childRows().length}
                          variant="neutral"
                        />
                      </div>
                      <Card.Description class="text-xs text-ink-muted">
                        {props.host.ui.t('label_deduped_note')}
                      </Card.Description>
                    </Card.Header>
                    <Card.Body class="flex flex-col gap-1.5 p-2.5 pt-1 text-xs">
                      <Show
                        when={childRows().length > 0}
                        fallback={
                          <p class="text-ink-muted">
                            {props.host.ui.t('label_no_children')}
                          </p>
                        }
                      >
                        <For each={attribution()}>
                          {(row) => (
                            <div
                              class="flex items-center justify-between gap-2 rounded-lg border border-edge-muted bg-surface px-2 py-1.5"
                              data-attribution-session={row.sessionId}
                            >
                              <div class="min-w-0">
                                <div class="flex items-center gap-1.5">
                                  <span class="truncate font-medium text-ink">
                                    {row.sessionId}
                                  </span>
                                  <Show when={row.isRoot}>
                                    <Badge variant="outline" size="xs">
                                      {props.host.ui.t('label_root_session')}
                                    </Badge>
                                  </Show>
                                  <Show when={row.unpricedCalls > 0}>
                                    <Badge
                                      variant="outline"
                                      size="xs"
                                      class="border-warning/40 bg-warning/10 text-warning-ink"
                                    >
                                      {props.host.ui.t('label_unpriced_count', {
                                        count: row.unpricedCalls,
                                      })}
                                    </Badge>
                                  </Show>
                                </div>
                                <Show when={row.parentIds.length > 0}>
                                  <div class="truncate text-ink-extra-muted">
                                    {row.parentIds.join(', ')} {' -> '}{' '}
                                    {row.sessionId}
                                  </div>
                                </Show>
                              </div>
                              <div class="shrink-0 text-right tabular-nums">
                                <div class="font-medium text-ink">
                                  {formatMoney(row.costUsd)} {r().currency}
                                </div>
                                <div class="text-ink-muted">
                                  {props.host.ui.t('label_child_share', {
                                    percent: row.sharePercent,
                                  })}
                                </div>
                              </div>
                            </div>
                          )}
                        </For>
                      </Show>
                    </Card.Body>
                  </Card>

                  <p class="text-xs text-ink-muted">
                    {props.host.ui.t('help_overview')}
                  </p>
                </div>
              );
            }}
          </Show>
        </Show>
      </Panel.Body>
    </Panel>
  );
}

export function WorkCostCard(props: ChatCardProps): JSX.Element {
  const { Badge, Card } = getExtensionUiKit();
  return (
    <Show when={isReport(props.result) ? props.result : undefined}>
      {(r) => (
        <Card variant="outlined" data-testid="work-cost-card">
          <Card.Body class="flex flex-col gap-1.5 p-2.5 text-xs">
            <div class="flex flex-wrap items-center gap-2">
              <Badge variant="secondary" size="xs">
                {props.host.ui.t('label_tariff_version', {
                  version: r().pricingVersion,
                })}
              </Badge>
              <Show when={r().partial}>
                <Badge
                  variant="outline"
                  size="xs"
                  class="border-warning/40 bg-warning/10 text-warning-ink"
                >
                  {props.host.ui.t('label_unpriced')}
                </Badge>
              </Show>
            </div>
            <span class="font-medium text-ink tabular-nums">
              {props.host.ui.t('label_family_total', {
                amount: formatMoney(r().familyTotalUsd),
                currency: r().currency,
              })}
            </span>
          </Card.Body>
        </Card>
      )}
    </Show>
  );
}

/** Additive `thread-header-row` slot showing session spend chip and budget ring. */
export function WorkCostHeaderChip(
  props: SlotProps<'thread-header-row'>
): JSX.Element {
  const { Badge, Button, ProgressRing } = getExtensionUiKit();
  const showChip = () => readBooleanSetting(props.host, 'show-chip', true);
  const chipShows = () =>
    readStringSetting(props.host, 'chip-shows', 'total-and-last-step');
  const sessionId = () =>
    props.props.conversation === 'agent'
      ? props.props.conversationId
      : undefined;

  const [report, { refetch }] = createResource(sessionId, (id) =>
    loadWorkCostReport(props.host, id)
  );
  onCleanup(
    subscribeWorkCost(async () => {
      await refetch();
    })
  );

  const budgetCapUsd = () =>
    readNumericSetting(props.host, 'session-budget-usd', 0);
  const includesChildren = () =>
    readBooleanSetting(props.host, 'budget-includes-children', false);

  return (
    <Show when={showChip() && report()}>
      {(r) => {
        const lastStep = () => r().steps[r().steps.length - 1];
        const budget = () =>
          evaluateBudget(r(), budgetCapUsd(), includesChildren());
        return (
          <div
            class="flex items-center gap-2 text-xs"
            data-testid="work-cost-header-chip"
            aria-label={props.host.ui.t('aria_header_chip')}
          >
            <Button
              type="button"
              variant="ghost"
              size="xs"
              onClick={() => {
                const id = sessionId();
                if (!id) return;
                void props.host.ui.open('cost-panel', {
                  type: 'agent-session',
                  id,
                  title: id,
                });
              }}
            >
              <Show when={budget()}>
                {(b) => (
                  <ProgressRing
                    size="sm"
                    fraction={Math.min(1, Math.max(0, b().ratio))}
                  />
                )}
              </Show>
              <span class="tabular-nums">
                {props.host.ui.t('label_header_chip', {
                  amount: formatMoney(r().familyTotalUsd),
                  currency: r().currency,
                })}
              </span>
              <Show when={chipShows() === 'total-and-last-step' && lastStep()}>
                {(step) => (
                  <span class="text-ink-muted tabular-nums">
                    {props.host.ui.t('label_last_step_chip', {
                      amount: formatMoney(step().costUsd),
                      currency: r().currency,
                    })}
                  </span>
                )}
              </Show>
              <Show when={r().partial}>
                <Badge
                  variant="outline"
                  size="xs"
                  class="border-warning/40 bg-warning/10 text-warning-ink"
                >
                  {props.host.ui.t('label_unpriced')}
                </Badge>
              </Show>
            </Button>
          </div>
        );
      }}
    </Show>
  );
}

/** `composerSource` banner provider helper (Phase 2 manifest wires role `banner`). */
export async function workCostBannerSource(
  host: Host,
  req: ComposerSourceRequest
): Promise<ComposerSourceRow[]> {
  if (req.role !== 'banner' || !req.sessionId) return [];
  if (!readBooleanSetting(host, 'show-chip', true)) return [];
  if (!host.permissions.has('sessions.read')) return [];
  const report = await loadWorkCostReport(host, req.sessionId).catch(
    () => undefined
  );
  if (!report) return [];
  const cap = readNumericSetting(host, 'session-budget-usd', 0);
  const includesChildren = readBooleanSetting(
    host,
    'budget-includes-children',
    false
  );
  const budget = evaluateBudget(report, cap, includesChildren);
  if (!budget || budget.alert === 'none') return [];
  const label =
    budget.alert === 'over'
      ? host.ui.t('label_budget_over', { percent: budget.percent })
      : host.ui.t('label_budget_near', { percent: budget.percent });
  return [
    {
      id: `budget-${report.sessionId}`,
      label,
      detail: host.ui.t('label_family_total', {
        amount: formatMoney(report.familyTotalUsd),
        currency: report.currency,
      }),
    },
  ];
}

export function WorkCostSettingsPage(props: ComponentProps): JSX.Element {
  const { Button, Card, Input, Select, ToggleSwitch } = getExtensionUiKit();
  const [showChip, setShowChip] = createSignal(
    readBooleanSetting(props.host, 'show-chip', true)
  );
  const [chipShows, setChipShows] = createSignal(
    readStringSetting(props.host, 'chip-shows', 'total-and-last-step')
  );
  const [currency, setCurrency] = createSignal(
    readStringSetting(props.host, 'display-currency', 'usd')
  );
  const [exchangeRate, setExchangeRate] = createSignal(
    String(readNumericSetting(props.host, 'exchange-rate', 1))
  );
  const [budgetUsd, setBudgetUsd] = createSignal(
    String(readNumericSetting(props.host, 'session-budget-usd', 0))
  );
  const [includeChildren, setIncludeChildren] = createSignal(
    readBooleanSetting(props.host, 'budget-includes-children', false)
  );
  const [budgetAlerts, setBudgetAlerts] = createSignal(
    readBooleanSetting(props.host, 'budget-alerts', true)
  );
  const [showCacheSplit, setShowCacheSplit] = createSignal(
    readBooleanSetting(props.host, 'show-cache-split', true)
  );

  const chipOptions: SelectOption[] = [
    {
      value: 'total-and-last-step',
      label: props.host.ui.t('setting_chip-shows_total_step'),
    },
    { value: 'total', label: props.host.ui.t('setting_chip-shows_total') },
  ];
  const currencyOptions: SelectOption[] = [
    { value: 'usd', label: props.host.ui.t('currency_usd') },
    { value: 'rub', label: props.host.ui.t('currency_rub') },
    { value: 'eur', label: props.host.ui.t('currency_eur') },
  ];

  const saveNumbers = async () => {
    const rate = Number(exchangeRate());
    const cap = Number(budgetUsd());
    if (Number.isFinite(rate) && rate >= 0.0001) {
      await props.host.settings.set('exchange-rate', rate);
    }
    if (Number.isFinite(cap) && cap >= 0) {
      await props.host.settings.set('session-budget-usd', cap);
    }
    props.host.ui.toast('toast_settings_saved');
  };

  return (
    <section
      class="flex flex-col gap-3 p-3 text-sm text-ink"
      data-testid="work-cost-settings"
    >
      <h3 class="font-medium text-ink">{props.host.ui.t('panel_settings')}</h3>
      <p class="text-xs text-ink-muted">{props.host.ui.t('help_overview')}</p>

      <Card variant="outlined">
        <Card.Header class="pb-1">
          <Card.Title class="text-xs font-medium text-ink">
            {props.host.ui.t('label_settings_display')}
          </Card.Title>
        </Card.Header>
        <Card.Body class="flex flex-col gap-2.5 p-3 pt-1 text-xs">
          <ToggleSwitch
            size="md"
            checked={showChip()}
            onChange={(checked: boolean) => {
              setShowChip(checked);
              void props.host.settings.set('show-chip', checked);
            }}
            label={props.host.ui.t('setting_show-chip_label')}
          />

          <ToggleSwitch
            size="md"
            checked={showCacheSplit()}
            onChange={(checked: boolean) => {
              setShowCacheSplit(checked);
              void props.host.settings.set('show-cache-split', checked);
            }}
            label={props.host.ui.t('setting_show-cache-split_label')}
          />

          <div class="flex flex-col gap-1">
            <span class="text-ink-muted">
              {props.host.ui.t('setting_chip-shows_label')}
            </span>
            <Select<SelectOption>
              options={chipOptions}
              optionValue="value"
              optionTextValue="label"
              value={
                chipOptions.find((o) => o.value === chipShows()) ??
                chipOptions[0]
              }
              onChange={(opt: SelectOption | null) => {
                if (!opt) return;
                setChipShows(opt.value);
                void props.host.settings.set('chip-shows', opt.value);
              }}
              aria-label={props.host.ui.t('setting_chip-shows_label')}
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

          <div class="flex flex-col gap-1">
            <span class="text-ink-muted">
              {props.host.ui.t('setting_display-currency_label')}
            </span>
            <Select<SelectOption>
              options={currencyOptions}
              optionValue="value"
              optionTextValue="label"
              value={
                currencyOptions.find((o) => o.value === currency()) ??
                currencyOptions[0]
              }
              onChange={(opt: SelectOption | null) => {
                if (!opt) return;
                setCurrency(opt.value);
                void props.host.settings.set('display-currency', opt.value);
              }}
              aria-label={props.host.ui.t('setting_display-currency_label')}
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
        </Card.Body>
      </Card>

      <Card variant="outlined">
        <Card.Header class="pb-1">
          <Card.Title class="text-xs font-medium text-ink">
            {props.host.ui.t('label_settings_budget')}
          </Card.Title>
        </Card.Header>
        <Card.Body class="flex flex-col gap-2.5 p-3 pt-1 text-xs">
          <div class="grid grid-cols-2 gap-2">
            <div class="flex flex-col gap-1">
              <span class="text-ink-muted">
                {props.host.ui.t('setting_exchange-rate_label')}
              </span>
              <Input
                type="number"
                size="sm"
                aria-label={props.host.ui.t('setting_exchange-rate_label')}
                value={exchangeRate()}
                onInput={(e: InputEvent) =>
                  setExchangeRate((e.currentTarget as HTMLInputElement).value)
                }
              />
            </div>
            <div class="flex flex-col gap-1">
              <span class="text-ink-muted">
                {props.host.ui.t('setting_session-budget-usd_label')}
              </span>
              <Input
                type="number"
                size="sm"
                aria-label={props.host.ui.t('setting_session-budget-usd_label')}
                value={budgetUsd()}
                onInput={(e: InputEvent) =>
                  setBudgetUsd((e.currentTarget as HTMLInputElement).value)
                }
              />
            </div>
          </div>

          <ToggleSwitch
            size="md"
            checked={includeChildren()}
            onChange={(checked: boolean) => {
              setIncludeChildren(checked);
              void props.host.settings.set('budget-includes-children', checked);
            }}
            label={props.host.ui.t('setting_budget-includes-children_label')}
          />

          <ToggleSwitch
            size="md"
            checked={budgetAlerts()}
            onChange={(checked: boolean) => {
              setBudgetAlerts(checked);
              void props.host.settings.set('budget-alerts', checked);
            }}
            label={props.host.ui.t('setting_budget-alerts_label')}
          />

          <div class="flex justify-end">
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={() => {
                void saveNumbers();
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

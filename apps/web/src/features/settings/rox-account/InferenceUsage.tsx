import { t } from '@app/lib/i18n';
import { Button } from '@ui';
import { createSignal, For, Match, Show, Switch } from 'solid-js';
import {
  SettingsCard,
  SettingsPage,
  SettingsRow,
  SettingsSection,
} from '../primitives';
import { AccountQuotaSection } from './AccountQuotaSection';
import {
  ScopeOwnershipNotice,
  useAccountScope,
  useScopedDraft,
  useScopedQuery,
} from './AccountScopeContext';
import type { InferenceUsageState } from './types';
import { buildSafeUsageExport } from './types';

export type InferenceUsageProps = {
  /** Optional callback for inspecting exported payload in tests or custom hosts. */
  onExportGenerated?: (payload: {
    format: 'csv' | 'json';
    content: string;
  }) => void;
};

export function InferenceUsage(props: InferenceUsageProps) {
  const scope = useAccountScope();
  const isPersonalScope = () => scope.scopeKind() === 'personal';

  const [period, setPeriod] = useScopedDraft<'7d' | '30d'>(() => '30d');
  const [selectedKeyId, setSelectedKeyId] = useScopedDraft(() => '');
  const [selectedModel, setSelectedModel] = useScopedDraft(() => '');
  const [lastExportFormat, setLastExportFormat] = createSignal<
    'csv' | 'json' | null
  >(null);

  const query = useScopedQuery<InferenceUsageState>(
    () => `inference-usage:${period()}:${selectedKeyId()}:${selectedModel()}`,
    (ctx) =>
      scope.client().fetchInferenceUsage(ctx, {
        period: period(),
        keyId: selectedKeyId() || undefined,
        model: selectedModel() || undefined,
      }),
    { enabled: isPersonalScope }
  );

  const triggerExport = (
    usage: Extract<InferenceUsageState, { kind: 'ready' }>,
    format: 'csv' | 'json'
  ) => {
    const content = buildSafeUsageExport(usage, format);
    setLastExportFormat(format);
    props.onExportGenerated?.({ format, content });
    if (
      typeof Blob !== 'undefined' &&
      typeof URL.createObjectURL === 'function'
    ) {
      try {
        const blob = new Blob([content], {
          type:
            format === 'csv' ? 'text/csv;charset=utf-8' : 'application/json',
        });
        const url = URL.createObjectURL(blob);
        const anchor = document.createElement('a');
        anchor.href = url;
        anchor.download = `rox-inference-usage-${period()}.${format}`;
        anchor.click();
        URL.revokeObjectURL(url);
      } catch {
        // Non-browser environment fallback already handled via onExportGenerated.
      }
    }
  };

  const formatMetricLatency = (ms: number | null): string =>
    ms === null ? t('roxAccount.noDataDash') : `${ms} ms`;

  return (
    <SettingsPage
      title={t('roxAccount.inferenceUsageTitle')}
      description={t('roxAccount.inferenceUsageDescription')}
      signpost={
        <div class="flex flex-col gap-1.5">
          <ScopeOwnershipNotice />
          <div class="text-xs text-ink-muted">
            {t('roxAccount.inferenceUsageSeparateBillingNotice')}
          </div>
        </div>
      }
    >
      <Show
        when={isPersonalScope()}
        fallback={
          <SettingsCard>
            <div class="p-4 text-sm text-ink-muted">
              {t('roxAccount.teamWorkspacePrivacyGuarantee')}
            </div>
          </SettingsCard>
        }
      >
        <AccountQuotaSection />
        <SettingsCard>
          <SettingsRow
            stackOnNarrow
            label={t('roxAccount.inferenceUsagePeriodLabel')}
          >
            <div class="flex flex-wrap items-center gap-2">
              <select
                aria-label={t('roxAccount.inferenceUsagePeriodLabel')}
                class="settings-input"
                value={period()}
                onChange={(event) =>
                  setPeriod(event.currentTarget.value as '7d' | '30d')
                }
              >
                <option value="7d">
                  {t('roxAccount.inferenceUsagePeriod7d')}
                </option>
                <option value="30d">
                  {t('roxAccount.inferenceUsagePeriod30d')}
                </option>
              </select>

              <Show
                when={
                  query.data()?.kind === 'ready' ||
                  query.data()?.kind === 'zero'
                }
              >
                {(() => {
                  const data = query.data() as
                    | Extract<InferenceUsageState, { kind: 'ready' }>
                    | Extract<InferenceUsageState, { kind: 'zero' }>;
                  return (
                    <>
                      <select
                        aria-label={t(
                          'roxAccount.inferenceUsageKeyFilterLabel'
                        )}
                        class="settings-input"
                        value={selectedKeyId()}
                        onChange={(event) =>
                          setSelectedKeyId(event.currentTarget.value)
                        }
                      >
                        <option value="">
                          {t('roxAccount.inferenceUsageAllKeys')}
                        </option>
                        <For each={data.keys}>
                          {(key) => (
                            <option value={key.id}>
                              {key.revoked
                                ? `${key.label} (${t('roxAccount.inferenceKeysStatusRevoked')})`
                                : key.label}
                            </option>
                          )}
                        </For>
                      </select>

                      <select
                        aria-label={t(
                          'roxAccount.inferenceUsageModelFilterLabel'
                        )}
                        class="settings-input"
                        value={selectedModel()}
                        onChange={(event) =>
                          setSelectedModel(event.currentTarget.value)
                        }
                      >
                        <option value="">
                          {t('roxAccount.inferenceUsageAllModels')}
                        </option>
                        <For each={data.models}>
                          {(model) => <option value={model}>{model}</option>}
                        </For>
                      </select>
                    </>
                  );
                })()}
              </Show>
            </div>
          </SettingsRow>
        </SettingsCard>

        <Show when={query.loading()}>
          <div role="status" class="text-sm text-ink-muted">
            {t('roxAccount.statusLoading')}
          </div>
        </Show>

        <Show when={query.data()}>
          {(state) => (
            <Switch>
              <Match when={state().kind === 'unavailable'}>
                <SettingsCard>
                  <div
                    data-usage-state="unavailable"
                    role="status"
                    class="flex flex-col gap-2 bg-alert-bg p-4 text-alert-ink"
                  >
                    <div class="text-sm font-medium">
                      {t('roxAccount.statusUnavailable')}
                    </div>
                    <p class="text-xs">
                      {t('roxAccount.inferenceUsageStateUnavailable')}
                    </p>
                    <span class="font-mono text-xs">
                      {t('roxAccount.referenceCodeLabel', {
                        code: (
                          state() as Extract<
                            InferenceUsageState,
                            { kind: 'unavailable' }
                          >
                        ).referenceCode,
                      })}
                    </span>
                    <div>
                      <Button
                        variant="secondary"
                        size="sm"
                        onClick={() => query.refetch()}
                      >
                        {t('roxAccount.retrySafe')}
                      </Button>
                    </div>
                  </div>
                </SettingsCard>
              </Match>

              <Match when={state().kind === 'disabled'}>
                <SettingsCard>
                  <div
                    data-usage-state="disabled"
                    role="status"
                    class="flex flex-col gap-1 p-4"
                  >
                    <div class="text-sm font-medium text-ink">
                      {t('roxAccount.statusDisabled')}
                    </div>
                    <p class="text-xs text-ink-muted">
                      {t('roxAccount.inferenceUsageStateDisabled')}
                    </p>
                  </div>
                </SettingsCard>
              </Match>

              <Match when={state().kind === 'error'}>
                {(() => {
                  const err = state() as Extract<
                    InferenceUsageState,
                    { kind: 'error' }
                  >;
                  return (
                    <SettingsCard>
                      <div
                        data-usage-state="error"
                        role="alert"
                        class="flex flex-col gap-2 p-4"
                      >
                        <div class="text-sm font-medium text-failure">
                          {t('roxAccount.statusError')}: {err.message}
                        </div>
                        <span class="font-mono text-xs text-ink-muted">
                          {t('roxAccount.referenceCodeLabel', {
                            code: err.referenceCode,
                          })}
                        </span>
                        <div>
                          <Button
                            variant="secondary"
                            size="sm"
                            onClick={() => query.refetch()}
                          >
                            {t('roxAccount.retrySafe')}
                          </Button>
                        </div>
                      </div>
                    </SettingsCard>
                  );
                })()}
              </Match>

              <Match when={state().kind === 'zero'}>
                {(() => {
                  const zero = state() as Extract<
                    InferenceUsageState,
                    { kind: 'zero' }
                  >;
                  return (
                    <SettingsCard>
                      <div
                        data-usage-state="zero"
                        role="status"
                        class="flex flex-col gap-2 p-4"
                      >
                        <div class="text-sm font-medium text-ink">
                          {t('roxAccount.statusZero')}
                        </div>
                        <p class="text-xs text-ink-muted">
                          {t('roxAccount.inferenceUsageStateZero')}
                        </p>
                        <div class="text-xs text-ink-extra-muted">
                          {t('roxAccount.inferenceUsageMetaLine', {
                            currency: zero.currency,
                            timezone: zero.timezone,
                            updated: zero.updatedAt,
                          })}
                        </div>
                        <div class="text-sm text-ink">
                          {t('roxAccount.inferenceUsageBalanceLabel')}:{' '}
                          <span class="font-medium">
                            {zero.balanceFormatted}
                          </span>
                        </div>
                      </div>
                    </SettingsCard>
                  );
                })()}
              </Match>

              <Match when={state().kind === 'ready'}>
                {(() => {
                  const ready = state() as Extract<
                    InferenceUsageState,
                    { kind: 'ready' }
                  >;
                  return (
                    <SettingsSection
                      title={t('roxAccount.inferenceUsageTitle')}
                      description={t('roxAccount.inferenceUsageMetaLine', {
                        currency: ready.currency,
                        timezone: ready.timezone,
                        updated: ready.updatedAt,
                      })}
                      actions={
                        <div class="flex flex-wrap items-center gap-2">
                          <Button
                            variant="secondary"
                            size="sm"
                            onClick={() => triggerExport(ready, 'csv')}
                          >
                            {t('roxAccount.inferenceUsageExportCsv')}
                          </Button>
                          <Button
                            variant="secondary"
                            size="sm"
                            onClick={() => triggerExport(ready, 'json')}
                          >
                            {t('roxAccount.inferenceUsageExportJson')}
                          </Button>
                        </div>
                      }
                    >
                      <SettingsCard>
                        <SettingsRow
                          label={t('roxAccount.inferenceUsageBalanceLabel')}
                        >
                          <span class="text-sm font-medium text-ink">
                            {ready.balanceFormatted}
                          </span>
                        </SettingsRow>
                        <SettingsRow
                          label={t('roxAccount.inferenceUsageCostLabel')}
                        >
                          <span class="text-sm font-medium text-ink">
                            {ready.totalCostFormatted}
                          </span>
                        </SettingsRow>
                        <SettingsRow
                          label={t('roxAccount.inferenceUsageInputTokensLabel')}
                        >
                          <span class="text-sm text-ink">
                            {ready.inputTokens.toLocaleString()}
                          </span>
                        </SettingsRow>
                        <SettingsRow
                          label={t(
                            'roxAccount.inferenceUsageCachedTokensLabel'
                          )}
                        >
                          <span class="text-sm text-ink">
                            {ready.cachedTokens.toLocaleString()}
                          </span>
                        </SettingsRow>
                        <SettingsRow
                          label={t(
                            'roxAccount.inferenceUsageOutputTokensLabel'
                          )}
                        >
                          <span class="text-sm text-ink">
                            {ready.outputTokens.toLocaleString()}
                          </span>
                        </SettingsRow>
                        <SettingsRow
                          label={t('roxAccount.inferenceUsageErrorsLabel')}
                        >
                          <span class="text-sm text-ink">
                            {ready.errorCount}
                          </span>
                        </SettingsRow>
                        <SettingsRow
                          label={t(
                            'roxAccount.inferenceUsageMedianLatencyLabel'
                          )}
                        >
                          <span
                            data-metric="median-latency"
                            class="text-sm text-ink"
                          >
                            {formatMetricLatency(ready.medianLatencyMs)}
                          </span>
                        </SettingsRow>
                        <SettingsRow
                          label={t('roxAccount.inferenceUsageP95LatencyLabel')}
                        >
                          <span
                            data-metric="p95-latency"
                            class="text-sm text-ink"
                          >
                            {formatMetricLatency(ready.p95LatencyMs)}
                          </span>
                        </SettingsRow>
                      </SettingsCard>
                      <p class="text-xs text-ink-extra-muted">
                        {t('roxAccount.inferenceUsageExportNotice')}
                        <Show when={lastExportFormat()}>
                          {(fmt) => ` (${fmt().toUpperCase()})`}
                        </Show>
                      </p>
                    </SettingsSection>
                  );
                })()}
              </Match>
            </Switch>
          )}
        </Show>
      </Show>
    </SettingsPage>
  );
}

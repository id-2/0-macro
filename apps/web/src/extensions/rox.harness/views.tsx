// SolidJS views for `rox.harness`.

import type { ComponentProps } from '@rox-one/extension-sdk';
import { getExtensionUiKit, useHostTranslate } from '@rox-one/extension-sdk/ui';
import { createSignal, For, type JSX, Show } from 'solid-js';
import {
  DEFAULT_CAPABILITIES,
  DEFAULT_SCORECARD,
  type DiagStatus,
  scorePercent,
} from './model';

function statusVariant(
  status: DiagStatus
): 'success' | 'outline' | 'secondary' {
  return status === 'ok' ? 'success' : 'outline';
}

function statusClass(status: DiagStatus): string | undefined {
  if (status === 'warn') {
    return 'border-warning/35 bg-warning-bg text-warning-ink';
  }
  if (status === 'error') {
    return 'border-failure/35 bg-failure-bg text-failure-ink';
  }
  return undefined;
}

export function HarnessPanel(props: ComponentProps): JSX.Element {
  const { Badge, Card, Panel, ProgressPill, Tabs } = getExtensionUiKit();
  const t = useHostTranslate(props.host);

  const [tab, setTab] = createSignal<'capabilities' | 'scorecard'>(
    'capabilities'
  );

  return (
    <Panel
      class="h-full min-h-0 text-sm text-ink"
      data-testid="harness-panel"
      aria-label={t('aria_harness_panel')}
    >
      <Panel.Header class="flex items-center justify-between gap-2">
        <span class="font-semibold text-ink">{t('panel_harness')}</span>
        <Badge size="xs" variant="success">
          {t('status_ok')}
        </Badge>
      </Panel.Header>

      <Panel.Toolbar>
        <Tabs
          size="sm"
          value={tab()}
          aria-label={t('aria_harness_panel')}
          onChange={(next: 'capabilities' | 'scorecard') => setTab(next)}
          options={[
            {
              value: 'capabilities',
              label: t('tab_capabilities'),
              count: DEFAULT_CAPABILITIES.length,
            },
            {
              value: 'scorecard',
              label: t('tab_scorecard'),
              count: DEFAULT_SCORECARD.length,
            },
          ]}
        />
      </Panel.Toolbar>

      <Panel.Body scroll class="p-3">
        <Show
          when={tab() === 'capabilities'}
          fallback={
            <Card variant="outlined" data-testid="harness-scorecard">
              <Card.Body class="overflow-x-auto p-2">
                <table class="w-full text-left text-xs">
                  <thead>
                    <tr class="border-b border-edge-muted text-ink-muted">
                      <th class="py-1.5 pr-2 font-medium">{t('col_suite')}</th>
                      <th class="py-1.5 pr-2 font-medium">{t('col_score')}</th>
                      <th class="py-1.5 font-medium">{t('col_status')}</th>
                    </tr>
                  </thead>
                  <tbody>
                    <For each={DEFAULT_SCORECARD}>
                      {(row) => (
                        <tr
                          class="border-b border-edge-muted/60 last:border-b-0"
                          data-testid={`harness-suite-${row.suite}`}
                        >
                          <td class="py-2 pr-2 font-mono text-ink">
                            {row.suite}
                          </td>
                          <td class="py-2 pr-2">
                            <ProgressPill
                              value={row.passed}
                              max={row.total}
                              label={`${scorePercent(row)}%`}
                            />
                          </td>
                          <td class="py-2">
                            <Badge
                              size="xs"
                              variant={statusVariant(row.status)}
                              class={statusClass(row.status)}
                            >
                              {t(`status_${row.status}`)}
                            </Badge>
                          </td>
                        </tr>
                      )}
                    </For>
                  </tbody>
                </table>
              </Card.Body>
            </Card>
          }
        >
          <Card variant="outlined" data-testid="harness-capabilities">
            <Card.Body class="overflow-x-auto p-2">
              <table class="w-full text-left text-xs">
                <thead>
                  <tr class="border-b border-edge-muted text-ink-muted">
                    <th class="py-1.5 pr-2 font-medium">{t('col_runtime')}</th>
                    <th class="py-1.5 pr-2 font-medium">{t('col_tools')}</th>
                    <th class="py-1.5 pr-2 font-medium">
                      {t('col_streaming')}
                    </th>
                    <th class="py-1.5 pr-2 font-medium">{t('col_sandbox')}</th>
                    <th class="py-1.5 font-medium">{t('col_status')}</th>
                  </tr>
                </thead>
                <tbody>
                  <For each={DEFAULT_CAPABILITIES}>
                    {(row) => (
                      <tr
                        class="border-b border-edge-muted/60 last:border-b-0"
                        data-testid={`harness-runtime-${row.runtimeId}`}
                      >
                        <td class="py-2 pr-2">
                          <div class="flex flex-col">
                            <span class="font-medium text-ink">
                              {row.label}
                            </span>
                            <span class="text-ink-subtle">
                              {row.diagnostic}
                            </span>
                          </div>
                        </td>
                        <td class="py-2 pr-2">
                          <Badge
                            size="xs"
                            variant={row.tools ? 'success' : 'secondary'}
                          >
                            {row.tools
                              ? t('cap_supported')
                              : t('cap_unsupported')}
                          </Badge>
                        </td>
                        <td class="py-2 pr-2">
                          <Badge
                            size="xs"
                            variant={row.streaming ? 'success' : 'secondary'}
                          >
                            {row.streaming
                              ? t('cap_supported')
                              : t('cap_unsupported')}
                          </Badge>
                        </td>
                        <td class="py-2 pr-2">
                          <Badge
                            size="xs"
                            variant={row.sandbox ? 'success' : 'secondary'}
                          >
                            {row.sandbox
                              ? t('cap_supported')
                              : t('cap_unsupported')}
                          </Badge>
                        </td>
                        <td class="py-2">
                          <Badge
                            size="xs"
                            variant={statusVariant(row.status)}
                            class={statusClass(row.status)}
                          >
                            {t(`status_${row.status}`)}
                          </Badge>
                        </td>
                      </tr>
                    )}
                  </For>
                </tbody>
              </table>
            </Card.Body>
          </Card>
        </Show>
      </Panel.Body>
    </Panel>
  );
}

// SolidJS views for `rox.agent-calendar` using @rox-one/extension-sdk/ui.

import type { ComponentProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Card,
  EmptyStatePanel,
  Panel,
  QueryChart,
  Tabs,
  useHostTranslate,
} from '@rox-one/extension-sdk/ui';
import { createEffect, createMemo, createSignal, For, Show } from 'solid-js';
import {
  type ActivityEntry,
  aggregateTimesheet,
  buildDayChartData,
  buildProjectChartData,
  loadActivityFromHost,
} from './model';

type CalendarTab = 'day' | 'project';

export function AgentCalendarPanel(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  const [entries, setEntries] = createSignal<ActivityEntry[]>([]);
  const [activeTab, setActiveTab] = createSignal<CalendarTab>('day');

  const hydrate = async () => {
    const loaded = await loadActivityFromHost(props.host);
    if (!props.host.context.signal.aborted) {
      setEntries(loaded);
    }
  };

  createEffect(() => {
    void hydrate();
  });

  const hasPermission = createMemo(() =>
    props.host.permissions.has('sessions.read')
  );
  const summary = createMemo(() => aggregateTimesheet(entries()));
  const chartData = createMemo(() =>
    activeTab() === 'day'
      ? buildDayChartData(summary(), t('chart_by_day_title'), t('series_hours'))
      : buildProjectChartData(
          summary(),
          t('chart_by_project_title'),
          t('series_hours')
        )
  );

  return (
    <Panel
      class="flex h-full flex-col gap-3 p-3"
      data-testid="agent-calendar-panel"
    >
      <Panel.Header class="flex flex-wrap items-center justify-between gap-2">
        <h3 class="text-sm font-semibold text-ink">
          {t('panel_calendar_title')}
        </h3>
        <div class="flex items-center gap-2">
          <Badge variant="outline" size="xs" data-testid="calendar-total-hours">
            {t('metric_total_hours', { hours: summary().totalHours })}
          </Badge>
          <Badge
            variant="outline"
            size="xs"
            data-testid="calendar-total-sessions"
          >
            {t('metric_total_sessions', { count: summary().totalSessions })}
          </Badge>
        </div>
      </Panel.Header>

      <Panel.Body class="flex min-h-0 flex-1 flex-col gap-3 overflow-auto">
        <Show
          when={hasPermission()}
          fallback={
            <EmptyStatePanel centered title={t('error_permission_denied')}>
              <p class="text-xs text-ink-muted">
                {t('error_permission_denied')}
              </p>
            </EmptyStatePanel>
          }
        >
          <Tabs
            aria-label={t('aria_view_tabs')}
            size="xs"
            value={activeTab()}
            onChange={(value: CalendarTab) => setActiveTab(value)}
            options={[
              { value: 'day', label: t('tab_by_day') },
              { value: 'project', label: t('tab_by_project') },
            ]}
          />

          <Show
            when={summary().totalSessions > 0}
            fallback={
              <EmptyStatePanel centered title={t('empty_title')}>
                <p class="text-xs text-ink-muted">{t('empty_body')}</p>
              </EmptyStatePanel>
            }
          >
            <div data-testid="calendar-chart">
              <QueryChart data={chartData()} />
            </div>

            <div class="flex flex-col gap-2" data-testid="calendar-breakdown">
              <Show
                when={activeTab() === 'day'}
                fallback={
                  <For each={summary().byProject}>
                    {(row) => (
                      <Card
                        variant="outlined"
                        class="border-edge-muted bg-panel"
                      >
                        <Card.Body class="flex items-center justify-between gap-2 p-2.5 text-xs">
                          <span class="font-medium text-ink">
                            {row.projectName}
                          </span>
                          <span class="text-ink-muted">
                            {t('row_breakdown', {
                              hours: row.hours,
                              sessions: row.sessions,
                            })}
                          </span>
                        </Card.Body>
                      </Card>
                    )}
                  </For>
                }
              >
                <For each={summary().byDay}>
                  {(row) => (
                    <Card variant="outlined" class="border-edge-muted bg-panel">
                      <Card.Body class="flex items-center justify-between gap-2 p-2.5 text-xs">
                        <span class="font-medium text-ink">{row.day}</span>
                        <span class="text-ink-muted">
                          {t('row_breakdown', {
                            hours: row.hours,
                            sessions: row.sessions,
                          })}
                        </span>
                      </Card.Body>
                    </Card>
                  )}
                </For>
              </Show>
            </div>
          </Show>
        </Show>
      </Panel.Body>
    </Panel>
  );
}

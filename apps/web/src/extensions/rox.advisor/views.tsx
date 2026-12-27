// SolidJS views for `rox.advisor`.

import type { ComponentProps, SlotProps } from '@rox-one/extension-sdk';
import { getExtensionUiKit, useHostTranslate } from '@rox-one/extension-sdk/ui';
import {
  createMemo,
  createResource,
  createSignal,
  For,
  type JSX,
  Show,
} from 'solid-js';
import {
  type AdvisorFinding,
  countOpenBlockers,
  DEFAULT_FINDINGS,
  type FindingSeverity,
  type FindingStatus,
  filterFindings,
  loadFindings,
  type SeverityFilter,
  saveFindings,
} from './model';

function severityBadgeVariant(
  severity: FindingSeverity
): 'outline' | 'secondary' {
  return severity === 'note' ? 'secondary' : 'outline';
}

function severityBadgeClass(severity: FindingSeverity): string | undefined {
  if (severity === 'blocker') {
    return 'border-failure/35 bg-failure-bg text-failure-ink';
  }
  if (severity === 'concern') {
    return 'border-warning/35 bg-warning-bg text-warning-ink';
  }
  return undefined;
}

export function AdvisorPanel(props: ComponentProps): JSX.Element {
  const { Badge, Button, Card, EmptyStatePanel, Panel, Tabs, toast } =
    getExtensionUiKit();
  const t = useHostTranslate(props.host);

  const [filter, setFilter] = createSignal<SeverityFilter>('all');
  const [findings, setFindings] = createSignal<AdvisorFinding[]>([
    ...DEFAULT_FINDINGS,
  ]);

  let mutated = false;
  createResource(async () => {
    const loaded = await loadFindings(props.host);
    if (!mutated) setFindings(loaded);
    return loaded;
  });

  const visible = createMemo(() => filterFindings(findings(), filter()));

  const updateStatus = async (id: string, status: FindingStatus) => {
    mutated = true;
    const next = findings().map((item) =>
      item.id === id ? { ...item, status } : item
    );
    setFindings(next);
    await saveFindings(props.host, next);
    toast.success(status === 'acked' ? t('toast_acked') : t('toast_dismissed'));
  };

  return (
    <Panel
      class="h-full min-h-0 text-sm text-ink"
      data-testid="advisor-panel"
      aria-label={t('aria_advisor_panel')}
    >
      <Panel.Header class="flex items-center justify-between gap-2">
        <span class="font-semibold text-ink">{t('panel_advisor')}</span>
        <Badge
          size="xs"
          variant={countOpenBlockers(findings()) > 0 ? 'outline' : 'success'}
          class={
            countOpenBlockers(findings()) > 0
              ? 'border-failure/35 bg-failure-bg text-failure-ink'
              : undefined
          }
          data-testid="advisor-blocker-badge"
        >
          {t('tab_blocker')}: {countOpenBlockers(findings())}
        </Badge>
      </Panel.Header>

      <Panel.Toolbar>
        <Tabs
          size="sm"
          value={filter()}
          aria-label={t('aria_advisor_panel')}
          onChange={(next: SeverityFilter) => setFilter(next)}
          options={[
            { value: 'all', label: t('tab_all'), count: findings().length },
            {
              value: 'blocker',
              label: t('tab_blocker'),
              count: filterFindings(findings(), 'blocker').length,
            },
            {
              value: 'concern',
              label: t('tab_concern'),
              count: filterFindings(findings(), 'concern').length,
            },
            {
              value: 'note',
              label: t('tab_note'),
              count: filterFindings(findings(), 'note').length,
            },
          ]}
        />
      </Panel.Toolbar>

      <Panel.Body scroll class="flex flex-col gap-2 p-3">
        <Show
          when={visible().length > 0}
          fallback={
            <EmptyStatePanel centered description={t('empty_findings')} />
          }
        >
          <For each={visible()}>
            {(item) => (
              <Card variant="outlined" data-testid={`advisor-item-${item.id}`}>
                <Card.Body class="flex flex-col gap-1.5 p-3 text-xs">
                  <div class="flex flex-wrap items-center justify-between gap-2">
                    <div class="flex items-center gap-1.5">
                      <Badge
                        size="xs"
                        variant={severityBadgeVariant(item.severity)}
                        class={severityBadgeClass(item.severity)}
                      >
                        {t(`severity_${item.severity}`)}
                      </Badge>
                      <Badge size="xs" variant="secondary">
                        {t(`status_${item.status}`)}
                      </Badge>
                    </div>
                    <span class="font-mono text-ink-subtle">
                      {item.location}
                    </span>
                  </div>
                  <span class="font-medium text-ink">{item.title}</span>
                  <p class="text-ink-muted">{item.detail}</p>
                  <div class="flex items-center gap-2 pt-1">
                    <Button
                      size="xs"
                      variant="secondary"
                      disabled={item.status === 'acked'}
                      data-testid={`advisor-ack-${item.id}`}
                      onClick={() => {
                        void updateStatus(item.id, 'acked');
                      }}
                    >
                      {t('action_ack')}
                    </Button>
                    <Button
                      size="xs"
                      variant="ghost"
                      disabled={item.status === 'dismissed'}
                      data-testid={`advisor-dismiss-${item.id}`}
                      onClick={() => {
                        void updateStatus(item.id, 'dismissed');
                      }}
                    >
                      {t('action_dismiss')}
                    </Button>
                  </div>
                </Card.Body>
              </Card>
            )}
          </For>
        </Show>
      </Panel.Body>
    </Panel>
  );
}

export function AdvisorApprovalSlot(
  props: SlotProps<'approval-detail'>
): JSX.Element {
  const { Badge, Card } = getExtensionUiKit();
  const t = useHostTranslate(props.host);
  const [findings] = createResource(() => loadFindings(props.host));
  const blockers = createMemo(() =>
    countOpenBlockers(findings() ?? DEFAULT_FINDINGS)
  );

  return (
    <Card
      variant="outlined"
      class={
        blockers() > 0
          ? 'border-failure/35 bg-failure-bg'
          : 'border-success/35 bg-success-bg'
      }
      data-testid="advisor-approval-slot"
      aria-label={t('aria_approval_slot')}
    >
      <Card.Body class="flex flex-col gap-1 p-2.5 text-xs">
        <div class="flex items-center justify-between gap-2">
          <span class="font-semibold text-ink">{t('approval_heading')}</span>
          <Badge
            size="xs"
            variant={blockers() > 0 ? 'outline' : 'success'}
            class={
              blockers() > 0
                ? 'border-failure/35 bg-failure-bg text-failure-ink'
                : undefined
            }
          >
            {props.props.toolName ?? props.props.requestId}
          </Badge>
        </div>
        <span class={blockers() > 0 ? 'text-failure-ink' : 'text-success-ink'}>
          {blockers() > 0
            ? t('approval_blocker_alert', { count: blockers() })
            : t('approval_clear')}
        </span>
      </Card.Body>
    </Card>
  );
}

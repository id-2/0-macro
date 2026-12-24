import type { ComponentProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  ConfirmDialog,
  CountBadge,
  EmptyStatePanel,
  Panel,
  ProgressPill,
  ProgressRing,
  QueryChart,
  Tabs,
  toast,
  useHostSetting,
  useHostStorage,
  useHostTranslate,
} from '@rox-one/extension-sdk/ui';
import { createMemo, createSignal, For, Show } from 'solid-js';
import {
  ALLOWLISTED_FIX_IDS,
  type AllowedFixId,
  buildUtilizationChartData,
  clampFraction,
  classifyHostHealth,
  FLEET_SNAPSHOT_KEY,
  type FleetHostSnapshot,
  fixLabelKey,
  type HostHealthLevel,
  isAllowlistedFixId,
  summarizeFleet,
} from './model';

function healthBadgeVariant(
  level: HostHealthLevel
): 'success' | 'accent' | 'secondary' | 'outline' {
  switch (level) {
    case 'normal':
      return 'success';
    case 'critical':
      return 'accent';
    case 'warn':
      return 'secondary';
    case 'offline':
      return 'outline';
  }
}

interface PendingFix {
  readonly host: FleetHostSnapshot;
  readonly fixId: AllowedFixId;
}

export function FleetPanel(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  const warnCpu = useHostSetting<number>(props.host, 'warn-cpu-percent', 80);
  const warnDisk = useHostSetting<number>(props.host, 'warn-disk-percent', 85);
  const showStopped = useHostSetting<boolean>(
    props.host,
    'show-stopped-containers',
    true
  );
  const hostsState = useHostStorage<FleetHostSnapshot[]>(
    props.host,
    FLEET_SNAPSHOT_KEY,
    []
  );
  const [filterMode, setFilterMode] = createSignal<'all' | 'alerts'>('all');
  const [pendingFix, setPendingFix] = createSignal<PendingFix | null>(null);
  const [busy, setBusy] = createSignal(false);

  const hosts = () => hostsState.value() ?? [];
  const canExecuteFix = () => props.host.permissions.has('process.launch');
  const summary = createMemo(() =>
    summarizeFleet(hosts(), warnCpu.value(), warnDisk.value())
  );
  const visibleHosts = createMemo(() => {
    const list = hosts();
    if (filterMode() === 'all') return list;
    return list.filter(
      (host) =>
        classifyHostHealth(host, warnCpu.value(), warnDisk.value()) !== 'normal'
    );
  });
  const chartData = createMemo(() =>
    buildUtilizationChartData(hosts(), t('label_chart_title'))
  );

  const requestFix = (host: FleetHostSnapshot, rawFixId: string) => {
    if (!isAllowlistedFixId(rawFixId)) {
      toast.failure(t('error_fix_not_allowlisted'));
      return;
    }
    setPendingFix({ host, fixId: rawFixId });
  };

  const handleConfirmFix = async () => {
    const pending = pendingFix();
    if (!pending) return;
    if (!isAllowlistedFixId(pending.fixId)) {
      toast.failure(t('error_fix_not_allowlisted'));
      setPendingFix(null);
      return;
    }
    setBusy(true);
    try {
      await props.host.storage.set(`fleet/fixes/${pending.host.hostId}`, {
        fixId: pending.fixId,
        requestedAt: Date.now(),
      });
      toast.success(
        t('toast_fix_executed', {
          fix: t(fixLabelKey(pending.fixId)),
          host: pending.host.hostname,
        })
      );
    } catch {
      toast.failure(t('error_fix_failed'));
    } finally {
      setBusy(false);
      setPendingFix(null);
    }
  };

  return (
    <Panel data-testid="machines-glance-panel" aria-label={t('panel_fleet')}>
      <Panel.Header class="justify-between gap-2">
        <div class="flex min-w-0 items-center gap-2">
          <h3 class="truncate text-sm font-medium text-ink">
            {t('panel_fleet')}
          </h3>
          <CountBadge count={summary().total} variant="neutral" />
          <Badge size="xs" variant="success">
            {t('label_status_pill', {
              online: summary().online,
              total: summary().total,
            })}
          </Badge>
          <Show when={summary().alerts > 0}>
            <Badge size="xs" variant="accent">
              {t('label_alert_count', { count: summary().alerts })}
            </Badge>
          </Show>
        </div>
        <div class="flex items-center gap-1.5">
          <Show when={!canExecuteFix()}>
            <Badge size="xs" variant="secondary">
              {t('label_permission_readonly')}
            </Badge>
          </Show>
          <Button
            type="button"
            variant="ghost"
            size="xs"
            disabled={hostsState.loading() || busy()}
            onClick={() => {
              void hostsState.reload();
            }}
          >
            {t('action_refresh')}
          </Button>
        </div>
      </Panel.Header>

      <Panel.Toolbar class="justify-between gap-2">
        <Tabs
          size="xs"
          aria-label={t('panel_fleet')}
          value={filterMode()}
          options={[
            { value: 'all', label: t('filter_all') },
            { value: 'alerts', label: t('filter_alerts') },
          ]}
          onChange={(next: 'all' | 'alerts') => setFilterMode(next)}
        />
      </Panel.Toolbar>

      <Panel.Body scroll class="flex flex-col gap-3 p-3">
        <Show when={chartData()}>{(data) => <QueryChart data={data()} />}</Show>

        <Show
          when={visibleHosts().length > 0}
          fallback={
            <EmptyStatePanel
              centered
              title={t('label_empty_title')}
              description={t('label_empty_description')}
            />
          }
        >
          <div class="flex flex-col gap-2">
            <For each={visibleHosts()}>
              {(host) => {
                const level = () =>
                  classifyHostHealth(host, warnCpu.value(), warnDisk.value());
                const visibleContainers = () =>
                  showStopped.value()
                    ? host.containers
                    : host.containers.filter((c) => c.state !== 'stopped');
                return (
                  <Card
                    variant="outlined"
                    data-testid={`fleet-host-${host.hostId}`}
                  >
                    <Card.Header class="flex-row items-center justify-between gap-2">
                      <div class="flex min-w-0 items-center gap-2">
                        <Card.Title class="truncate font-mono text-xs text-ink">
                          {host.hostname}
                        </Card.Title>
                        <Badge size="xs" variant={healthBadgeVariant(level())}>
                          {t(`label_level_${level()}`)}
                        </Badge>
                      </div>
                      <span class="font-mono text-xs text-ink-subtle">
                        {host.updatedAt}
                      </span>
                    </Card.Header>

                    <Card.Body class="flex flex-col gap-3 pt-0 text-xs">
                      <div class="grid grid-cols-1 gap-2 sm:grid-cols-3">
                        <div class="flex items-center gap-2">
                          <ProgressRing
                            size="md"
                            fraction={clampFraction(host.cpuPercent)}
                          />
                          <div class="flex flex-col gap-1">
                            <span class="text-ink-muted">{t('label_cpu')}</span>
                            <ProgressPill
                              value={host.cpuPercent}
                              max={100}
                              label={`${Math.round(host.cpuPercent)}%`}
                              size="xs"
                            />
                          </div>
                        </div>
                        <div class="flex items-center gap-2">
                          <ProgressRing
                            size="md"
                            fraction={clampFraction(host.ramPercent)}
                          />
                          <div class="flex flex-col gap-1">
                            <span class="text-ink-muted">{t('label_ram')}</span>
                            <ProgressPill
                              value={host.ramPercent}
                              max={100}
                              label={`${Math.round(host.ramPercent)}%`}
                              size="xs"
                            />
                          </div>
                        </div>
                        <div class="flex items-center gap-2">
                          <ProgressRing
                            size="md"
                            fraction={clampFraction(host.diskPercent)}
                          />
                          <div class="flex flex-col gap-1">
                            <span class="text-ink-muted">
                              {t('label_disk')}
                            </span>
                            <ProgressPill
                              value={host.diskPercent}
                              max={100}
                              label={`${Math.round(host.diskPercent)}%`}
                              size="xs"
                            />
                          </div>
                        </div>
                      </div>

                      <div class="grid grid-cols-1 gap-2 md:grid-cols-2">
                        <div class="flex flex-col gap-1">
                          <span class="font-medium text-ink">
                            {t('label_ports')}
                          </span>
                          <div class="flex flex-wrap gap-1">
                            <For each={host.ports}>
                              {(port) => (
                                <Badge size="xs" variant="outline">
                                  {`${port.protocol}:${port.port} (${port.process})`}
                                </Badge>
                              )}
                            </For>
                          </div>
                        </div>

                        <div class="flex flex-col gap-1">
                          <span class="font-medium text-ink">
                            {t('label_containers')}
                          </span>
                          <div class="flex flex-wrap gap-1">
                            <For each={visibleContainers()}>
                              {(container) => (
                                <Badge
                                  size="xs"
                                  variant={
                                    container.state === 'running'
                                      ? 'success'
                                      : container.state === 'restarting'
                                        ? 'accent'
                                        : 'secondary'
                                  }
                                >
                                  {`${container.name}: ${container.state}`}
                                </Badge>
                              )}
                            </For>
                          </div>
                        </div>
                      </div>

                      <div class="flex flex-col gap-1.5 border-t border-edge-muted pt-2">
                        <span class="font-medium text-ink">
                          {t('label_maintenance')}
                        </span>
                        <div class="flex flex-wrap gap-1.5">
                          <For each={ALLOWLISTED_FIX_IDS}>
                            {(fixId) => (
                              <Button
                                type="button"
                                variant="secondary"
                                size="xs"
                                disabled={
                                  !canExecuteFix() || !host.online || busy()
                                }
                                data-testid={`fleet-fix-${host.hostId}-${fixId}`}
                                onClick={() => requestFix(host, fixId)}
                              >
                                {t(fixLabelKey(fixId))}
                              </Button>
                            )}
                          </For>
                        </div>
                      </div>
                    </Card.Body>
                  </Card>
                );
              }}
            </For>
          </div>
        </Show>
      </Panel.Body>

      <ConfirmDialog
        open={pendingFix() !== null}
        onOpenChange={(open: boolean) => {
          if (!open) setPendingFix(null);
        }}
        title={t('dialog_fix_title')}
        body={t('dialog_fix_description', {
          fix: pendingFix() ? t(fixLabelKey(pendingFix()!.fixId)) : '',
          host: pendingFix()?.host.hostname ?? '',
        })}
        confirmLabel={t('action_confirm_fix')}
        cancelLabel={t('action_cancel')}
        tone="danger"
        pending={busy()}
        onConfirm={() => {
          void handleConfirmFix();
        }}
      />
    </Panel>
  );
}

export function FleetStatus(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  const warnCpu = useHostSetting<number>(props.host, 'warn-cpu-percent', 80);
  const warnDisk = useHostSetting<number>(props.host, 'warn-disk-percent', 85);
  const hostsState = useHostStorage<FleetHostSnapshot[]>(
    props.host,
    FLEET_SNAPSHOT_KEY,
    []
  );
  const summary = createMemo(() =>
    summarizeFleet(hostsState.value() ?? [], warnCpu.value(), warnDisk.value())
  );

  return (
    <div
      class="flex items-center gap-1.5 text-xs"
      data-testid="machines-glance-status-bar"
    >
      <ProgressPill
        value={summary().online}
        max={Math.max(1, summary().total)}
        label={t('label_status_pill', {
          online: summary().online,
          total: summary().total,
        })}
        size="xs"
      />
      <Show when={summary().alerts > 0}>
        <Badge size="xs" variant="accent">
          {t('label_alert_count', { count: summary().alerts })}
        </Badge>
      </Show>
    </div>
  );
}

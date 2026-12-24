export const FLEET_SNAPSHOT_KEY = 'fleet/snapshots';

export const ALLOWLISTED_FIX_IDS = [
  'prune-stopped-containers',
  'clear-build-cache',
  'restart-stale-worker',
  'vacuum-journal-logs',
  'rotate-temp-artifacts',
] as const;

export type AllowedFixId = (typeof ALLOWLISTED_FIX_IDS)[number];
export type HostHealthLevel = 'normal' | 'warn' | 'critical' | 'offline';
export type ContainerState = 'running' | 'stopped' | 'restarting';

export interface ListeningPort {
  readonly port: number;
  readonly protocol: 'tcp' | 'udp';
  readonly process: string;
}

export interface HostContainer {
  readonly id: string;
  readonly name: string;
  readonly image: string;
  readonly state: ContainerState;
}

export interface FleetHostSnapshot {
  readonly hostId: string;
  readonly hostname: string;
  readonly online: boolean;
  readonly cpuPercent: number;
  readonly ramPercent: number;
  readonly diskPercent: number;
  readonly updatedAt: string;
  readonly ports: readonly ListeningPort[];
  readonly containers: readonly HostContainer[];
}

export interface FleetSummary {
  readonly total: number;
  readonly online: number;
  readonly alerts: number;
  readonly critical: number;
}

export interface FleetChartPoint {
  readonly x: string;
  readonly label: string;
  readonly series: string;
  readonly value: number;
  readonly tip: string;
}

export interface FleetChartData {
  readonly mark: 'bar';
  readonly config: {
    readonly x: string;
    readonly y: string[];
    readonly title: string;
  };
  readonly stack: false;
  readonly title: string;
  readonly scale: 'category';
  readonly categories: string[];
  readonly series: string[];
  readonly points: FleetChartPoint[];
  readonly omitted: number;
}

const FIX_ID_SET = new Set<string>(ALLOWLISTED_FIX_IDS);

export function isAllowlistedFixId(
  candidate: string
): candidate is AllowedFixId {
  return FIX_ID_SET.has(candidate);
}

export function fixLabelKey(fixId: AllowedFixId): string {
  switch (fixId) {
    case 'prune-stopped-containers':
      return 'fix_prune_stopped_containers';
    case 'clear-build-cache':
      return 'fix_clear_build_cache';
    case 'restart-stale-worker':
      return 'fix_restart_stale_worker';
    case 'vacuum-journal-logs':
      return 'fix_vacuum_journal_logs';
    case 'rotate-temp-artifacts':
      return 'fix_rotate_temp_artifacts';
  }
}

export function clampFraction(percent: number): number {
  if (!Number.isFinite(percent)) return 0;
  return Math.max(0, Math.min(1, percent / 100));
}

export function classifyHostHealth(
  host: FleetHostSnapshot,
  warnCpu: number,
  warnDisk: number
): HostHealthLevel {
  if (!host.online) return 'offline';
  if (
    host.cpuPercent >= 95 ||
    host.ramPercent >= 95 ||
    host.diskPercent >= 95
  ) {
    return 'critical';
  }
  if (
    host.cpuPercent >= warnCpu ||
    host.ramPercent >= warnCpu ||
    host.diskPercent >= warnDisk
  ) {
    return 'warn';
  }
  return 'normal';
}

export function summarizeFleet(
  hosts: readonly FleetHostSnapshot[],
  warnCpu: number,
  warnDisk: number
): FleetSummary {
  let online = 0;
  let alerts = 0;
  let critical = 0;
  for (const host of hosts) {
    if (host.online) online += 1;
    const level = classifyHostHealth(host, warnCpu, warnDisk);
    if (level === 'critical') {
      alerts += 1;
      critical += 1;
    } else if (level === 'warn' || level === 'offline') {
      alerts += 1;
    }
  }
  return { total: hosts.length, online, alerts, critical };
}

export function buildUtilizationChartData(
  hosts: readonly FleetHostSnapshot[],
  title: string
): FleetChartData | null {
  if (hosts.length === 0) return null;
  const series = ['CPU', 'RAM', 'Disk'];
  const points: FleetChartPoint[] = [];
  for (const host of hosts) {
    const entries: Array<[string, number]> = [
      ['CPU', Math.round(host.cpuPercent)],
      ['RAM', Math.round(host.ramPercent)],
      ['Disk', Math.round(host.diskPercent)],
    ];
    for (const [metric, value] of entries) {
      points.push({
        x: host.hostname,
        label: host.hostname,
        series: metric,
        value,
        tip: `${host.hostname} ${metric}: ${value}%`,
      });
    }
  }
  return {
    mark: 'bar',
    config: { x: 'host', y: series, title },
    stack: false,
    title,
    scale: 'category',
    categories: hosts.map((h) => h.hostname),
    series,
    points,
    omitted: 0,
  };
}

export function recordFixAuditKey(hostId: string, fixId: AllowedFixId): string {
  return `fleet/last-fix/${hostId}/${fixId}`;
}

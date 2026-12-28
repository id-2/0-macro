import { makePersistedState } from '@app/lib/persistence';
import { platformFetch } from '@core/util/platformFetch';
import { createSignal } from 'solid-js';
import { z } from 'zod';

export type ServerContainer = {
  name: string;
  status: string;
  health: string;
};

export type ServerTelemetry = {
  host: {
    cpu_count: number;
    cpu_pct: number;
    loadavg: number[];
    ram: {
      pct: number;
      used_gb: number;
      total_gb: number;
      available_gb: number;
    };
    disk: { pct: number; used_gb: number; total_gb: number; free_gb: number };
    uptime_hours: number;
    private_google_access: { ok: boolean; resolved_ip: string };
  };
  summary: {
    running: number;
    total: number;
    unhealthy: number;
    grafana_alloy_up: boolean;
    drive_worker_gate_up: boolean;
  };
  containers: ServerContainer[];
};

export const LOG_TAIL_LINES = 120;

/** The app's own page answered: this deployment has no telemetry service. That
 *  is a missing source, not a fault of the host. */
export class TelemetryNotConnected extends Error {}

/**
 * Host telemetry is served next to the app by the production host itself, not
 * by a backend service in this repository. It admits only a signed-in session.
 */
async function getTelemetry(path: string, failure: string): Promise<unknown> {
  const response = await platformFetch(`/infra-telemetry/${path}`, {
    method: 'GET',
    cache: 'no-store',
  });
  if (response.status === 404) throw new TelemetryNotConnected(failure);
  if (!response.ok) throw new Error(`${failure} (HTTP ${response.status})`);
  try {
    return await response.json();
  } catch {
    // Without the telemetry service the proxy answers with the app's own page.
    throw new TelemetryNotConnected(
      `${failure}: сервис телеметрии не подключён`
    );
  }
}

export async function fetchServerTelemetry(): Promise<ServerTelemetry> {
  return (await getTelemetry(
    'summary',
    'Не удалось загрузить телеметрию'
  )) as ServerTelemetry;
}

export async function fetchContainerLogs(container: string): Promise<string> {
  const body = (await getTelemetry(
    `logs?container=${encodeURIComponent(container)}&tail=${LOG_TAIL_LINES}`,
    'Не удалось прочитать логи'
  )) as { logs?: string };
  return body.logs || '(логов пока нет)';
}

const TREND_POINTS = 24;

/** Appends a sample and keeps the last two minutes at one sample per 5 s. */
export function appendTrend(samples: number[], next: number): number[] {
  return [...samples.slice(1 - TREND_POINTS), next];
}

export function loadColor(percent: number): string {
  if (percent >= 85) return 'var(--color-failure)';
  if (percent >= 70) return 'var(--color-warning)';
  return 'var(--color-success)';
}

export function isProblemContainer(container: ServerContainer): boolean {
  return ['unhealthy', 'exited', 'dead'].includes(container.health);
}

export function filterContainers(
  containers: ServerContainer[],
  search: string,
  onlyProblems: boolean
): ServerContainer[] {
  const needle = search.trim().toLowerCase();
  return containers.filter(
    (container) =>
      (!onlyProblems || isProblemContainer(container)) &&
      (!needle ||
        container.name.toLowerCase().includes(needle) ||
        container.status.toLowerCase().includes(needle))
  );
}

const dashboardsSchema = z
  .array(z.object({ id: z.string(), label: z.string(), url: z.string() }))
  .nonempty();

export type GrafanaDashboard = z.infer<typeof dashboardsSchema>[number];

const DEFAULT_DASHBOARDS: GrafanaDashboard[] = [
  { id: 'overview', label: 'Общий дашборд', url: '' },
  { id: 'logs', label: 'Логи (Loki)', url: '' },
  { id: 'host', label: 'Метрики хоста', url: '' },
  { id: 'traces', label: 'Трассировки (Tempo)', url: '' },
];

const DASHBOARDS_KEY = 'rox:owner:grafana-dashboards:v1';

/** Dashboard links are kept in this browser only. */
export function createGrafanaDashboards() {
  return makePersistedState(
    createSignal<GrafanaDashboard[]>(DEFAULT_DASHBOARDS),
    {
      storages: {
        restore: () =>
          dashboardsSchema.safeParse(
            JSON.parse(localStorage.getItem(DASHBOARDS_KEY) ?? 'null')
          ).data,
        write: (value) =>
          localStorage.setItem(DASHBOARDS_KEY, JSON.stringify(value)),
      },
    }
  );
}

/** Frame address for a dashboard link, or '' when the link can't be framed. */
export function dashboardFrameUrl(link: string, reloads = 0): string {
  let url: URL;
  try {
    url = new URL(link.trim());
  } catch {
    return '';
  }
  if (url.protocol !== 'https:' && url.protocol !== 'http:') return '';
  if (
    url.hostname.endsWith('.grafana.net') &&
    !url.searchParams.has('kiosk') &&
    !url.pathname.includes('/public-dashboards/')
  ) {
    url.searchParams.set('kiosk', 'tv');
  }
  if (reloads > 0) url.searchParams.set('_r', String(reloads));
  return url.toString();
}

import { fireAndForget } from '@core/util/fireAndForget';
import { Button } from '@ui/components/Button';
import {
  createEffect,
  createMemo,
  createSignal,
  For,
  type JSX,
  Match,
  onCleanup,
  onMount,
  Show,
  Switch,
} from 'solid-js';
import { OwnerLoading } from './OwnerAdmin';
import {
  appendTrend,
  createGrafanaDashboards,
  dashboardFrameUrl,
  fetchContainerLogs,
  fetchServerTelemetry,
  filterContainers,
  isProblemContainer,
  LOG_TAIL_LINES,
  loadColor,
  type ServerTelemetry,
} from './server-telemetry';

const REFRESH_INTERVAL_MS = 5000;
const SAVED_NOTICE_MS = 2500;

const PANEL_STYLE: JSX.CSSProperties = {
  background: '#ffffff',
  border: '1px solid #e2e8f0',
  'border-radius': '10px',
  padding: '16px',
};
const PANEL_HEAD_STYLE: JSX.CSSProperties = {
  display: 'flex',
  'justify-content': 'space-between',
  'font-size': '12px',
  color: '#64748b',
};
const NOTE_STYLE: JSX.CSSProperties = {
  'margin-top': '8px',
  'font-size': '12px',
  color: '#64748b',
};
const VALUE_STYLE: JSX.CSSProperties = {
  color: '#0f172a',
  'font-family': 'monospace',
};
const INPUT_STYLE: JSX.CSSProperties = {
  border: '1px solid #cbd5e1',
  'border-radius': '8px',
  'font-size': '13px',
  background: '#ffffff',
  color: '#0f172a',
};

function toggleStyle(active: boolean): JSX.CSSProperties {
  return {
    padding: '7px 14px',
    'border-radius': '8px',
    'font-size': '13px',
    'font-weight': active ? '600' : '500',
    border: active ? '1px solid #0f172a' : '1px solid #e2e8f0',
    background: active ? '#0f172a' : '#ffffff',
    color: active ? '#ffffff' : '#334155',
    cursor: 'pointer',
  };
}

type MonitoringTab = 'live' | 'containers' | 'grafana';

/** Live production host telemetry, container logs, and Grafana dashboards. */
export function Monitoring() {
  const [tab, setTab] = createSignal<MonitoringTab>('live');
  const [telemetry, setTelemetry] = createSignal<ServerTelemetry>();
  const [error, setError] = createSignal<string>();
  const [cpuTrend, setCpuTrend] = createSignal<number[]>([]);
  const [ramTrend, setRamTrend] = createSignal<number[]>([]);
  const [autoRefresh, setAutoRefresh] = createSignal(true);
  const [fullscreen, setFullscreen] = createSignal(false);

  const load = async () => {
    try {
      const next = await fetchServerTelemetry();
      setTelemetry(next);
      setError(undefined);
      setCpuTrend((samples) => appendTrend(samples, next.host.cpu_pct));
      setRamTrend((samples) => appendTrend(samples, next.host.ram.pct));
    } catch (failure) {
      setError(
        failure instanceof Error
          ? failure.message
          : 'Нет связи с сервером телеметрии'
      );
    }
  };
  const refresh = () => fireAndForget(load(), 'owner-monitoring');

  onMount(refresh);
  createEffect(() => {
    if (!autoRefresh()) return;
    const timer = setInterval(refresh, REFRESH_INTERVAL_MS);
    onCleanup(() => clearInterval(timer));
  });

  return (
    <section
      aria-label="Мониторинг и Grafana Cloud"
      class="owner-section owner-stack"
      style={
        tab() === 'grafana' && fullscreen()
          ? {
              position: 'fixed',
              inset: '0',
              'z-index': '60',
              background: '#f8fafc',
              padding: '20px',
              overflow: 'auto',
            }
          : undefined
      }
    >
      <div class="owner-card-head">
        <div>
          <h2>Мониторинг и Grafana Cloud</h2>
          <p class="owner-note">
            Живая телеметрия сервера rox-prod (europe-west1-b · n4-standard-4),
            логи 40+ контейнеров и дашборды Grafana Cloud.
          </p>
        </div>
        <div
          style={{
            display: 'flex',
            'align-items': 'center',
            gap: '10px',
            'flex-wrap': 'wrap',
          }}
        >
          <label
            style={{
              display: 'inline-flex',
              'align-items': 'center',
              gap: '6px',
              'font-size': '12px',
              color: '#475569',
              cursor: 'pointer',
            }}
          >
            <input
              type="checkbox"
              checked={autoRefresh()}
              onChange={(event) => setAutoRefresh(event.currentTarget.checked)}
            />
            Авто 5с
          </label>
          <Button type="button" variant="secondary" size="sm" onClick={refresh}>
            Обновить
          </Button>
        </div>
      </div>

      <div style={{ display: 'flex', gap: '8px', 'flex-wrap': 'wrap' }}>
        <button
          type="button"
          aria-pressed={tab() === 'live'}
          style={toggleStyle(tab() === 'live')}
          onClick={() => setTab('live')}
        >
          Живой мониторинг сервера
        </button>
        <button
          type="button"
          aria-pressed={tab() === 'containers'}
          style={toggleStyle(tab() === 'containers')}
          onClick={() => setTab('containers')}
        >
          Контейнеры и логи ({telemetry()?.summary.running ?? '…'}/
          {telemetry()?.summary.total ?? '…'})
        </button>
        <button
          type="button"
          aria-pressed={tab() === 'grafana'}
          style={toggleStyle(tab() === 'grafana')}
          onClick={() => setTab('grafana')}
        >
          Дашборды Grafana Cloud
        </button>
      </div>

      <Show when={error()}>
        {(message) => (
          <div class="owner-status owner-status-error" role="alert">
            {message()}
          </div>
        )}
      </Show>

      <Switch>
        <Match when={tab() === 'live'}>
          <Show
            when={telemetry()}
            fallback={
              <Show when={!error()}>
                <OwnerLoading label="Загружаю живые метрики rox-prod…" />
              </Show>
            }
          >
            {(current) => (
              <LiveMetrics
                telemetry={current()}
                cpuTrend={cpuTrend()}
                ramTrend={ramTrend()}
              />
            )}
          </Show>
        </Match>
        <Match when={tab() === 'containers'}>
          <ContainerLogs telemetry={telemetry()} />
        </Match>
        <Match when={tab() === 'grafana'}>
          <GrafanaDashboards
            fullscreen={fullscreen()}
            onFullscreenChange={setFullscreen}
          />
        </Match>
      </Switch>
    </section>
  );
}

function LiveMetrics(props: {
  telemetry: ServerTelemetry;
  cpuTrend: number[];
  ramTrend: number[];
}) {
  const host = () => props.telemetry.host;
  const summary = () => props.telemetry.summary;

  return (
    <div class="owner-stack">
      <div
        style={{
          display: 'grid',
          'grid-template-columns': 'repeat(auto-fit, minmax(210px, 1fr))',
          gap: '12px',
        }}
      >
        <LoadCard
          title={`Процессор (${host().cpu_count} vCPU)`}
          percent={host().cpu_pct}
          note={`Load: ${host().loadavg.join(' / ')}`}
        />
        <LoadCard
          title="Память (DDR5)"
          percent={host().ram.pct}
          note={`${host().ram.used_gb} / ${host().ram.total_gb} ГБ (свободно ${host().ram.available_gb} ГБ)`}
        />
        <LoadCard
          title="Диск (Hyperdisk 3k IOPS)"
          percent={host().disk.pct}
          note={`${host().disk.used_gb} / ${host().disk.total_gb} ГБ (свободно ${host().disk.free_gb} ГБ)`}
        />
        <div style={PANEL_STYLE}>
          <div style={PANEL_HEAD_STYLE}>
            <span>Контейнеры Docker</span>
            <strong style={VALUE_STYLE}>
              {summary().running}/{summary().total}
            </strong>
          </div>
          <div
            style={{
              'margin-top': '8px',
              'font-size': '16px',
              'font-weight': '600',
              color: summary().unhealthy === 0 ? '#166534' : '#991b1b',
            }}
          >
            {summary().unhealthy === 0
              ? 'Все сервисы здоровы'
              : `Проблемных: ${summary().unhealthy}`}
          </div>
          <div style={{ ...NOTE_STYLE, 'margin-top': '4px' }}>
            Аптайм хоста: {host().uptime_hours} ч
          </div>
        </div>
      </div>

      <div
        style={{
          display: 'grid',
          'grid-template-columns': 'repeat(auto-fit, minmax(220px, 1fr))',
          gap: '10px',
        }}
      >
        <div
          class={`owner-status ${summary().grafana_alloy_up ? 'owner-status-ok' : 'owner-status-error'}`}
        >
          <strong>Grafana Cloud Alloy:</strong>{' '}
          {summary().grafana_alloy_up
            ? 'Стримит OTLP (eu-central-0)'
            : 'Остановлен'}
        </div>
        <div
          class={`owner-status ${host().private_google_access.ok ? 'owner-status-ok' : 'owner-status-error'}`}
        >
          <strong>Private Google Access ($0):</strong>{' '}
          {host().private_google_access.resolved_ip}
        </div>
        <div
          class="owner-status"
          classList={{ 'owner-status-ok': summary().drive_worker_gate_up }}
        >
          <strong>Cloudflare Drive Worker:</strong>{' '}
          {summary().drive_worker_gate_up ? 'Активен (0 egress)' : 'Выключен'}
        </div>
      </div>

      <div
        style={{
          display: 'grid',
          'grid-template-columns': 'repeat(auto-fit, minmax(280px, 1fr))',
          gap: '12px',
        }}
      >
        <TrendCard
          title="Тренд CPU (последние 2 мин)"
          percent={host().cpu_pct}
          samples={props.cpuTrend}
        />
        <TrendCard
          title="Тренд RAM (последние 2 мин)"
          percent={host().ram.pct}
          samples={props.ramTrend}
        />
      </div>
    </div>
  );
}

function LoadCard(props: { title: string; percent: number; note: string }) {
  return (
    <div style={PANEL_STYLE}>
      <div style={PANEL_HEAD_STYLE}>
        <span>{props.title}</span>
        <strong style={VALUE_STYLE}>{props.percent}%</strong>
      </div>
      <div
        style={{
          'margin-top': '10px',
          height: '8px',
          background: '#e2e8f0',
          'border-radius': '999px',
          overflow: 'hidden',
        }}
      >
        <div
          style={{
            height: '100%',
            transition: 'width 0.3s',
            width: `${Math.min(100, props.percent)}%`,
            background: loadColor(props.percent),
          }}
        />
      </div>
      <div style={NOTE_STYLE}>{props.note}</div>
    </div>
  );
}

function TrendCard(props: {
  title: string;
  percent: number;
  samples: number[];
}) {
  return (
    <div style={PANEL_STYLE}>
      <div style={{ ...PANEL_HEAD_STYLE, 'margin-bottom': '8px' }}>
        <span>{props.title}</span>
        <strong style={VALUE_STYLE}>{props.percent}%</strong>
      </div>
      <div
        style={{
          display: 'flex',
          'align-items': 'flex-end',
          gap: '3px',
          height: '64px',
        }}
      >
        <For each={props.samples}>
          {(sample) => (
            <div
              title={`${sample}%`}
              style={{
                flex: '1',
                'border-radius': '3px 3px 0 0',
                height: `${Math.max(6, Math.min(100, sample))}%`,
                background: loadColor(sample),
              }}
            />
          )}
        </For>
      </div>
    </div>
  );
}

function ContainerLogs(props: { telemetry: ServerTelemetry | undefined }) {
  const [search, setSearch] = createSignal('');
  const [onlyProblems, setOnlyProblems] = createSignal(false);
  const [selected, setSelected] = createSignal<string>();
  const [logs, setLogs] = createSignal('');
  const [loading, setLoading] = createSignal(false);
  let latestRequest = 0;

  const containers = createMemo(() =>
    filterContainers(
      props.telemetry?.containers ?? [],
      search(),
      onlyProblems()
    )
  );

  const loadLogs = async (name: string) => {
    const request = ++latestRequest;
    setSelected(name);
    setLoading(true);
    let text: string;
    try {
      text = await fetchContainerLogs(name);
    } catch (failure) {
      text =
        failure instanceof Error ? failure.message : 'Ошибка загрузки логов';
    }
    // A slow answer for one container must not land under another's name.
    if (request !== latestRequest) return;
    setLogs(text);
    setLoading(false);
  };
  const openLogs = (name: string) =>
    fireAndForget(loadLogs(name), 'owner-monitoring');

  return (
    <div
      style={{
        display: 'grid',
        'grid-template-columns': 'repeat(auto-fit, minmax(340px, 1fr))',
        gap: '14px',
        'align-items': 'start',
      }}
    >
      <div style={PANEL_STYLE}>
        <div
          style={{
            display: 'flex',
            gap: '8px',
            'margin-bottom': '10px',
            'align-items': 'center',
          }}
        >
          <input
            type="text"
            aria-label="Поиск контейнера"
            placeholder="Поиск контейнера (postgres, email, storage)…"
            value={search()}
            onInput={(event) => setSearch(event.currentTarget.value)}
            style={{ ...INPUT_STYLE, flex: '1', padding: '7px 10px' }}
          />
          <label
            style={{
              display: 'inline-flex',
              'align-items': 'center',
              gap: '5px',
              'font-size': '12px',
              color: '#475569',
              cursor: 'pointer',
              'white-space': 'nowrap',
            }}
          >
            <input
              type="checkbox"
              checked={onlyProblems()}
              onChange={(event) => setOnlyProblems(event.currentTarget.checked)}
            />
            Проблемные
          </label>
        </div>
        <div
          style={{
            'max-height': '540px',
            'overflow-y': 'auto',
            border: '1px solid #e2e8f0',
            'border-radius': '8px',
          }}
        >
          <For each={containers()}>
            {(container) => {
              const problem = isProblemContainer(container);
              return (
                <button
                  type="button"
                  onClick={() => openLogs(container.name)}
                  style={{
                    display: 'flex',
                    width: '100%',
                    'justify-content': 'space-between',
                    'align-items': 'center',
                    padding: '8px 10px',
                    border: 'none',
                    'text-align': 'left',
                    cursor: 'pointer',
                    background:
                      selected() === container.name ? '#f1f5f9' : '#ffffff',
                  }}
                >
                  <div style={{ 'min-width': '0' }}>
                    <div
                      style={{
                        ...VALUE_STYLE,
                        'font-size': '12px',
                        'font-weight': '600',
                        overflow: 'hidden',
                        'text-overflow': 'ellipsis',
                      }}
                    >
                      {container.name}
                    </div>
                    <div style={{ 'font-size': '11px', color: '#64748b' }}>
                      {container.status}
                    </div>
                  </div>
                  <span
                    style={{
                      'margin-left': '8px',
                      padding: '2px 7px',
                      'border-radius': '999px',
                      'font-size': '11px',
                      'font-weight': '600',
                      'flex-shrink': '0',
                      background: problem ? '#fef2f2' : '#f0fdf4',
                      color: problem ? '#991b1b' : '#166534',
                      border: problem
                        ? '1px solid #fca5a5'
                        : '1px solid #86efac',
                    }}
                  >
                    {container.health}
                  </span>
                </button>
              );
            }}
          </For>
        </div>
      </div>

      <div style={PANEL_STYLE}>
        <div
          style={{
            display: 'flex',
            'justify-content': 'space-between',
            'align-items': 'center',
            'margin-bottom': '8px',
          }}
        >
          <strong style={{ ...VALUE_STYLE, 'font-size': '12px' }}>
            {selected() ? `Логи: ${selected()}` : 'Выбери контейнер слева'}
          </strong>
          <Show when={selected()}>
            {(name) => (
              <Button
                type="button"
                variant="secondary"
                size="sm"
                onClick={() => openLogs(name())}
              >
                {loading() ? 'Загрузка…' : 'Обновить логи'}
              </Button>
            )}
          </Show>
        </div>
        <pre
          style={{
            height: '540px',
            margin: '0',
            padding: '12px',
            overflow: 'auto',
            background: '#0f172a',
            color: '#e2e8f0',
            'border-radius': '8px',
            'font-family': 'monospace',
            'font-size': '11px',
            'line-height': '1.5',
            'white-space': 'pre-wrap',
            'word-break': 'break-all',
          }}
        >
          {logs() ||
            `Кликни по любому контейнеру слева — последние ${LOG_TAIL_LINES} строк логов откроются здесь без SSH.`}
        </pre>
      </div>
    </div>
  );
}

function GrafanaDashboards(props: {
  fullscreen: boolean;
  onFullscreenChange: (fullscreen: boolean) => void;
}) {
  const [dashboards, setDashboards] = createGrafanaDashboards();
  const [selectedId, setSelectedId] = createSignal(dashboards()[0].id);
  const selected = createMemo(
    () => dashboards().find(({ id }) => id === selectedId()) ?? dashboards()[0]
  );
  const [link, setLink] = createSignal(selected().url);
  const [reloads, setReloads] = createSignal(0);
  const [saved, setSaved] = createSignal(false);
  let savedTimer: ReturnType<typeof setTimeout> | undefined;
  onCleanup(() => clearTimeout(savedTimer));

  const frameUrl = createMemo(() =>
    dashboardFrameUrl(selected().url, reloads())
  );

  const select = (id: string) => {
    setSelectedId(id);
    setLink(selected().url);
    setSaved(false);
  };
  const save = () => {
    const url = link().trim();
    const id = selected().id;
    setDashboards((current) =>
      current.map((item) => (item.id === id ? { ...item, url } : item))
    );
    setReloads((count) => count + 1);
    setSaved(true);
    clearTimeout(savedTimer);
    savedTimer = setTimeout(() => setSaved(false), SAVED_NOTICE_MS);
  };

  return (
    <div class="owner-stack">
      <div
        style={{
          display: 'flex',
          'justify-content': 'space-between',
          'align-items': 'center',
          'flex-wrap': 'wrap',
          gap: '8px',
        }}
      >
        <div style={{ display: 'flex', gap: '6px', 'flex-wrap': 'wrap' }}>
          <For each={dashboards()}>
            {(item) => (
              <button
                type="button"
                aria-pressed={item.id === selected().id}
                style={toggleStyle(item.id === selected().id)}
                onClick={() => select(item.id)}
              >
                {item.label}
              </button>
            )}
          </For>
        </div>
        <div style={{ display: 'flex', gap: '8px', 'align-items': 'center' }}>
          <Button
            type="button"
            variant="secondary"
            size="sm"
            onClick={() => props.onFullscreenChange(!props.fullscreen)}
          >
            {props.fullscreen ? 'Свернуть' : 'На весь экран'}
          </Button>
          <Show when={dashboardFrameUrl(selected().url) && selected().url}>
            {(url) => (
              <a
                href={url()}
                target="_blank"
                rel="noopener noreferrer"
                style={{
                  padding: '6px 10px',
                  border: '1px solid #cbd5e1',
                  'border-radius': '8px',
                  'font-size': '12px',
                  color: '#0f172a',
                  'text-decoration': 'none',
                  background: '#ffffff',
                }}
              >
                Открыть в Grafana ↗
              </a>
            )}
          </Show>
        </div>
      </div>

      <div style={{ display: 'flex', gap: '8px', 'flex-wrap': 'wrap' }}>
        <input
          type="url"
          aria-label="Ссылка на дашборд"
          placeholder="Вставь URL дашборда Grafana Cloud (Share → Public dashboard или https://*.grafana.net/...)"
          value={link()}
          onInput={(event) => setLink(event.currentTarget.value)}
          onKeyDown={(event) => {
            if (event.key === 'Enter') save();
          }}
          style={{
            ...INPUT_STYLE,
            flex: '1',
            'min-width': '280px',
            padding: '8px 12px',
          }}
        />
        <Button type="button" variant="primary" size="sm" onClick={save}>
          {saved() ? 'Сохранено ✓' : 'Сохранить'}
        </Button>
      </div>

      <Show
        when={frameUrl()}
        fallback={
          <div
            class="owner-status"
            style={{ padding: '28px', 'text-align': 'center' }}
          >
            <div
              style={{
                'font-weight': '600',
                color: '#0f172a',
                'margin-bottom': '6px',
              }}
            >
              Телеметрия rox-prod уже идёт в Grafana Cloud (eu-central-0 ·
              instance 1973886)
            </div>
            <div class="owner-note">
              Открой дашборд в Grafana Cloud →{' '}
              <strong>Share → Public dashboard</strong>, вставь ссылку в поле
              выше и нажми <strong>Сохранить</strong>.
            </div>
          </div>
        }
      >
        {(url) => (
          <iframe
            src={url()}
            title={`Grafana Cloud — ${selected().label}`}
            sandbox="allow-same-origin allow-scripts allow-popups allow-forms"
            referrerpolicy="no-referrer"
            style={{
              width: '100%',
              height: props.fullscreen ? 'calc(100vh - 180px)' : '620px',
              border: '1px solid #e2e8f0',
              'border-radius': '10px',
              background: '#0f172a',
            }}
          />
        )}
      </Show>
    </div>
  );
}

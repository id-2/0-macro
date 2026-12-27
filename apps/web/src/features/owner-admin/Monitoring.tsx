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
import { OwnerTime } from './present';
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
  TelemetryNotConnected,
} from './server-telemetry';

const REFRESH_INTERVAL_MS = 5000;
const SAVED_NOTICE_MS = 2500;

const PANEL_STYLE: JSX.CSSProperties = {
  background: 'var(--color-surface)',
  border: '1px solid var(--color-edge)',
  'border-radius': '10px',
  padding: '16px',
};
const PANEL_HEAD_STYLE: JSX.CSSProperties = {
  display: 'flex',
  'justify-content': 'space-between',
  'font-size': '12px',
  color: 'var(--color-ink-muted)',
};
const NOTE_STYLE: JSX.CSSProperties = {
  'margin-top': '8px',
  'font-size': '12px',
  color: 'var(--color-ink-muted)',
};
const VALUE_STYLE: JSX.CSSProperties = {
  color: 'var(--color-ink)',
  'font-family': 'monospace',
};
const INPUT_STYLE: JSX.CSSProperties = {
  border: '1px solid var(--color-edge)',
  'border-radius': '8px',
  'font-size': '13px',
  background: 'var(--color-surface)',
  color: 'var(--color-ink)',
};

function toggleStyle(active: boolean): JSX.CSSProperties {
  return {
    padding: '7px 14px',
    'border-radius': '8px',
    'font-size': '13px',
    border: '1px solid var(--color-edge)',
    background: active
      ? 'color-mix(in oklch, var(--color-accent) 10%, var(--color-surface))'
      : 'var(--color-surface)',
    color: 'var(--color-ink)',
    cursor: 'pointer',
  };
}

type MonitoringTab = 'live' | 'containers' | 'grafana';

/** Live production host telemetry, container logs, and Grafana dashboards. */
export function Monitoring() {
  const [tab, setTab] = createSignal<MonitoringTab>('live');
  const [telemetry, setTelemetry] = createSignal<ServerTelemetry>();
  const [error, setError] = createSignal<string>();
  const [notConnected, setNotConnected] = createSignal(false);
  const [receivedAt, setReceivedAt] = createSignal<string>();
  const [cpuTrend, setCpuTrend] = createSignal<number[]>([]);
  const [ramTrend, setRamTrend] = createSignal<number[]>([]);
  const [autoRefresh, setAutoRefresh] = createSignal(true);
  const [fullscreen, setFullscreen] = createSignal(false);

  const load = async () => {
    try {
      const next = await fetchServerTelemetry();
      setTelemetry(next);
      setReceivedAt(new Date().toISOString());
      setError(undefined);
      setNotConnected(false);
      setCpuTrend((samples) => appendTrend(samples, next.host.cpu_pct));
      setRamTrend((samples) => appendTrend(samples, next.host.ram.pct));
    } catch (failure) {
      if (failure instanceof TelemetryNotConnected) {
        setNotConnected(true);
        setError(undefined);
        return;
      }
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
    // Nothing answers here, so a repeat every few seconds only adds noise.
    if (!autoRefresh() || notConnected()) return;
    const timer = setInterval(refresh, REFRESH_INTERVAL_MS);
    onCleanup(() => clearInterval(timer));
  });

  return (
    <section
      aria-label="Сервер и Grafana"
      class="owner-section owner-stack"
      style={
        tab() === 'grafana' && fullscreen()
          ? {
              position: 'fixed',
              inset: '0',
              'z-index': '60',
              background: 'var(--color-surface-1)',
              padding: '20px',
              overflow: 'auto',
            }
          : undefined
      }
    >
      <div class="owner-card-head">
        <div>
          <h2>Сервер и Grafana</h2>
          <p class="owner-note">
            Нагрузка сервера, контейнеры, их логи и дашборды Grafana Cloud. Что
            сервисы сделали для людей, смотрите в «Состоянии сервисов».{' '}
            <Show when={receivedAt()}>
              {(at) => (
                <>
                  Последний ответ сервера: <OwnerTime value={at()} />.
                </>
              )}
            </Show>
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
              color: 'var(--color-ink-muted)',
              cursor: 'pointer',
            }}
          >
            <input
              type="checkbox"
              checked={autoRefresh()}
              onChange={(event) => setAutoRefresh(event.currentTarget.checked)}
            />
            Обновлять каждые 5 секунд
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
          Нагрузка сервера
        </button>
        <button
          type="button"
          aria-pressed={tab() === 'containers'}
          style={toggleStyle(tab() === 'containers')}
          onClick={() => setTab('containers')}
        >
          Контейнеры и логи
          <Show when={telemetry()}>
            {(current) => (
              <>
                {' '}
                ({current().summary.running} из {current().summary.total})
              </>
            )}
          </Show>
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
            <Show when={telemetry()}>
              {' '}
              Ниже последний полученный ответ, он мог устареть.
            </Show>
          </div>
        )}
      </Show>

      <Switch>
        <Match when={notConnected() && tab() !== 'grafana'}>
          <div class="owner-status" role="status">
            Сервис телеметрии сервера здесь не подключён, поэтому нагрузка и
            логи неизвестны. Это не означает сбой. Работу почты, календаря и
            других сервисов показывает раздел «Состояние сервисов», дашборды
            Grafana доступны на соседней вкладке.
          </div>
        </Match>
        <Match when={tab() === 'live'}>
          <Show
            when={telemetry()}
            fallback={
              <Show when={!error()}>
                <OwnerLoading label="Загружаю показатели сервера…" />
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
          note={`Средняя нагрузка за 1, 5 и 15 минут: ${host().loadavg.join(' / ')}`}
        />
        <LoadCard
          title="Память"
          percent={host().ram.pct}
          note={`${host().ram.used_gb} / ${host().ram.total_gb} ГБ (свободно ${host().ram.available_gb} ГБ)`}
        />
        <LoadCard
          title="Диск"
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
              'font-weight': '500',
              color: 'var(--color-ink)',
            }}
          >
            {summary().unhealthy === 0
              ? 'Проблемных нет'
              : `С проблемами: ${summary().unhealthy}`}
          </div>
          <div style={{ ...NOTE_STYLE, 'margin-top': '4px' }}>
            Сервер работает без перезапуска {host().uptime_hours} ч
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
          <strong>Сбор данных для Grafana:</strong>{' '}
          {summary().grafana_alloy_up ? 'передаёт данные' : 'остановлен'}
        </div>
        <div
          class={`owner-status ${host().private_google_access.ok ? 'owner-status-ok' : 'owner-status-error'}`}
        >
          <strong>Внутренний доступ к Google:</strong>{' '}
          {host().private_google_access.resolved_ip}
        </div>
        <div
          class="owner-status"
          classList={{ 'owner-status-ok': summary().drive_worker_gate_up }}
        >
          <strong>Раздача файлов диска:</strong>{' '}
          {summary().drive_worker_gate_up ? 'включена' : 'выключена'}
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
          title="Процессор, последние 2 минуты"
          percent={host().cpu_pct}
          samples={props.cpuTrend}
        />
        <TrendCard
          title="Память, последние 2 минуты"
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
          background: 'var(--color-surface-3)',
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
              color: 'var(--color-ink-muted)',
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
            border: '1px solid var(--color-edge)',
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
                      selected() === container.name
                        ? 'var(--color-surface-2)'
                        : 'var(--color-surface)',
                  }}
                >
                  <div style={{ 'min-width': '0' }}>
                    <div
                      style={{
                        ...VALUE_STYLE,
                        'font-size': '12px',
                        'font-weight': '500',
                        overflow: 'hidden',
                        'text-overflow': 'ellipsis',
                      }}
                    >
                      {container.name}
                    </div>
                    <div
                      style={{
                        'font-size': '11px',
                        color: 'var(--color-ink-muted)',
                      }}
                    >
                      {container.status}
                    </div>
                  </div>
                  <span
                    style={{
                      'margin-left': '8px',
                      padding: '2px 7px',
                      'border-radius': '999px',
                      'font-size': '11px',
                      'font-weight': '500',
                      'flex-shrink': '0',
                      background: problem
                        ? 'var(--color-failure-bg)'
                        : 'var(--color-success-bg)',
                      color: 'var(--color-ink)',
                      border: problem
                        ? '1px solid transparent'
                        : '1px solid transparent',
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
            {selected() ? `Логи: ${selected()}` : 'Выберите контейнер слева'}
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
            background: 'var(--color-surface-2)',
            color: 'var(--color-ink)',
            'border-radius': '8px',
            'font-family': 'monospace',
            'font-size': '11px',
            'line-height': '1.5',
            'white-space': 'pre-wrap',
            'word-break': 'break-all',
          }}
        >
          {logs() ||
            `Выберите контейнер слева, и здесь появятся последние ${LOG_TAIL_LINES} строк его логов.`}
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
                  border: '1px solid var(--color-edge)',
                  'border-radius': '8px',
                  'font-size': '12px',
                  color: 'var(--color-ink)',
                  'text-decoration': 'none',
                  background: 'var(--color-surface)',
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
          placeholder="https://…grafana.net/public-dashboards/…"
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
                'font-weight': '500',
                color: 'var(--color-ink)',
                'margin-bottom': '6px',
              }}
            >
              Ссылка на дашборд ещё не добавлена
            </div>
            <div class="owner-note">
              Откройте дашборд в Grafana Cloud, выберите{' '}
              <strong>Share, Public dashboard</strong>, вставьте ссылку в поле
              выше и нажмите «Сохранить». Ссылка хранится только в этом
              браузере.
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
              border: '1px solid var(--color-edge)',
              'border-radius': '10px',
              background: 'var(--color-surface-2)',
            }}
          />
        )}
      </Show>
    </div>
  );
}

import { createMemo, For } from 'solid-js';

export type MacStatusStripProps = {
  roxdOnline?: boolean;
  roxdLatencyMs?: number;
  tokensUsed?: number;
  tokensLimit?: number;
  sparklinePoints?: number[];
  storageUsedGb?: number;
  storageLimitGb?: number;
  activeAgents?: number;
  syncLabel?: string;
};

const DEFAULT_SPARKLINE = [18, 24, 21, 35, 32, 46, 41, 58, 52, 64];

function buildSparklinePath(points: number[], width: number, height: number) {
  if (points.length === 0) return '';
  const max = Math.max(...points, 1);
  const min = Math.min(...points, 0);
  const range = Math.max(max - min, 1);
  const stepX = points.length > 1 ? width / (points.length - 1) : width;

  return points
    .map((value, idx) => {
      const x = (idx * stepX).toFixed(1);
      const y = (height - ((value - min) / range) * (height - 2) - 1).toFixed(
        1
      );
      return `${x},${y}`;
    })
    .join(' ');
}

function formatCompactTokens(value: number): string {
  if (value >= 1_000_000) return `${(value / 1_000_000).toFixed(1)}M`;
  if (value >= 1_000) return `${Math.round(value / 1_000)}k`;
  return String(value);
}

/**
 * Imprinted macOS top status widgets: flush directly on the panel with hairline
 * vertical dividers and zero card slab/border underneath.
 */
export function MacStatusStrip(props: MacStatusStripProps) {
  const roxdOnline = () => props.roxdOnline ?? true;
  const roxdLatencyMs = () => props.roxdLatencyMs ?? 12;
  const tokensUsed = () => props.tokensUsed ?? 342_000;
  const tokensLimit = () => props.tokensLimit ?? 1_000_000;
  const tokenRatio = createMemo(() =>
    Math.min(
      100,
      Math.max(0, Math.round((tokensUsed() / Math.max(tokensLimit(), 1)) * 100))
    )
  );
  const sparkline = () => props.sparklinePoints ?? DEFAULT_SPARKLINE;
  const sparklinePath = createMemo(() =>
    buildSparklinePath(sparkline(), 54, 16)
  );
  const storageUsedGb = () => props.storageUsedGb ?? 18.4;
  const storageLimitGb = () => props.storageLimitGb ?? 50;
  const activeAgents = () => props.activeAgents ?? 3;
  const syncLabel = () => props.syncLabel ?? 'Синхронизировано';

  const segments = [
    {
      id: 'roxd',
      render: () => (
        <div class="flex items-center gap-2">
          <span
            class={`relative flex size-2 shrink-0 items-center justify-center rounded-full ${
              roxdOnline() ? 'bg-emerald-500' : 'bg-amber-500'
            }`}
            aria-hidden="true"
          >
            {roxdOnline() ? (
              <span class="absolute inline-flex size-2 animate-ping rounded-full bg-emerald-400/70" />
            ) : null}
          </span>
          <div class="flex flex-col leading-none">
            <span class="text-[10px] font-medium uppercase tracking-wide text-ink-extra-muted">
              roxd
            </span>
            <span class="mt-0.5 text-[11px] font-medium tabular-nums text-ink">
              {roxdOnline() ? `Online · ${roxdLatencyMs()} мс` : 'Offline'}
            </span>
          </div>
        </div>
      ),
    },
    {
      id: 'tokens',
      render: () => (
        <div class="flex items-center gap-2">
          <span
            class="flex size-5 shrink-0 items-center justify-center rounded-md bg-sky-500/12 text-sky-600 dark:text-sky-400"
            aria-hidden="true"
          >
            <svg
              viewBox="0 0 16 16"
              class="size-3 fill-none stroke-current"
              stroke-width="1.5"
            >
              <path
                d="M8 2v12M3.5 5.5 8 2l4.5 3.5M4 11l4 3 4-3"
                stroke-linecap="round"
                stroke-linejoin="round"
              />
            </svg>
          </span>
          <div class="flex min-w-[108px] flex-col leading-none">
            <div class="flex items-baseline justify-between gap-2">
              <span class="text-[10px] font-medium text-ink-extra-muted">
                Токены
              </span>
              <span class="text-[10px] tabular-nums text-ink-muted">
                {formatCompactTokens(tokensUsed())}/
                {formatCompactTokens(tokensLimit())}
              </span>
            </div>
            <div class="mt-1 h-1 w-full overflow-hidden rounded-full bg-edge-muted/60">
              <div
                class="h-full rounded-full bg-sky-500 transition-[width]"
                style={{ width: `${tokenRatio()}%` }}
              />
            </div>
          </div>
        </div>
      ),
    },
    {
      id: 'activity-spark',
      render: () => (
        <div class="flex items-center gap-2">
          <span
            class="flex size-5 shrink-0 items-center justify-center rounded-md bg-violet-500/12 text-violet-600 dark:text-violet-400"
            aria-hidden="true"
          >
            <svg
              viewBox="0 0 16 16"
              class="size-3 fill-none stroke-current"
              stroke-width="1.5"
            >
              <path
                d="M2 10.5 5.5 7l3 3 5.5-5.5"
                stroke-linecap="round"
                stroke-linejoin="round"
              />
            </svg>
          </span>
          <div class="flex flex-col leading-none">
            <span class="text-[10px] font-medium text-ink-extra-muted">
              Пульс · 7д
            </span>
            <svg
              viewBox="0 0 54 16"
              class="mt-0.5 h-4 w-[54px] overflow-visible text-violet-500/90"
              aria-hidden="true"
            >
              <polyline
                fill="none"
                stroke="currentColor"
                stroke-width="1.5"
                stroke-linecap="round"
                stroke-linejoin="round"
                points={sparklinePath()}
              />
            </svg>
          </div>
        </div>
      ),
    },
    {
      id: 'storage',
      render: () => (
        <div class="flex items-center gap-2">
          <span
            class="flex size-5 shrink-0 items-center justify-center rounded-md bg-amber-500/12 text-amber-600 dark:text-amber-400"
            aria-hidden="true"
          >
            <svg
              viewBox="0 0 16 16"
              class="size-3 fill-none stroke-current"
              stroke-width="1.5"
            >
              <rect x="2.5" y="3.5" width="11" height="9" rx="2" />
              <path d="M2.5 8h11" />
            </svg>
          </span>
          <div class="flex flex-col leading-none">
            <span class="text-[10px] font-medium text-ink-extra-muted">
              Диск
            </span>
            <span class="mt-0.5 text-[11px] font-medium tabular-nums text-ink">
              {storageUsedGb().toFixed(1)} / {storageLimitGb()} ГБ
            </span>
          </div>
        </div>
      ),
    },
    {
      id: 'agents',
      render: () => (
        <div class="flex items-center gap-2">
          <span
            class="flex size-5 shrink-0 items-center justify-center rounded-md bg-emerald-500/12 text-emerald-600 dark:text-emerald-400"
            aria-hidden="true"
          >
            <svg
              viewBox="0 0 16 16"
              class="size-3 fill-none stroke-current"
              stroke-width="1.5"
            >
              <circle cx="8" cy="5.5" r="2.2" />
              <path d="M3.5 13a4.5 4.5 0 0 1 9 0" stroke-linecap="round" />
            </svg>
          </span>
          <div class="flex flex-col leading-none">
            <span class="text-[10px] font-medium text-ink-extra-muted">
              Агенты
            </span>
            <span class="mt-0.5 text-[11px] font-medium tabular-nums text-ink">
              {activeAgents()} активны · {syncLabel()}
            </span>
          </div>
        </div>
      ),
    },
  ];

  return (
    <div
      data-testid="mac-status-strip"
      class="flex w-full flex-wrap items-center gap-y-2 border-b border-edge-muted/60 bg-transparent px-1 py-2 md:flex-nowrap md:divide-x md:divide-edge-muted/60"
    >
      <For each={segments}>
        {(segment) => (
          <div class="flex shrink-0 items-center px-3 first:pl-0 last:pr-0">
            {segment.render()}
          </div>
        )}
      </For>
    </div>
  );
}

import { createSignal, For, Show } from 'solid-js';

export const DEFAULT_ASK_ROX_MODEL = 'Rox R1 Max';
export const ASK_ROX_MODELS = [
  'Rox R1 Max',
  'Rox R1 Mini',
  'Claude Sonnet',
  'GPT-5',
] as const;

export const ASK_ROX_MODES = ['Чат', 'Агент', 'Поиск'] as const;
export type AskRoxMode = (typeof ASK_ROX_MODES)[number];

export const ASK_ROX_MENTION_CHIPS = [
  '@Диск',
  '@Чаты',
  '@Задачи',
  '@Базы',
] as const;

export type AskRoxSubmitPayload = {
  prompt: string;
  mode: AskRoxMode;
  model: string;
};

export type AskRoxWidgetProps = {
  defaultModel?: string;
  onSubmit?: (payload: AskRoxSubmitPayload) => void;
};

export function AskRoxWidget(props: AskRoxWidgetProps) {
  const [prompt, setPrompt] = createSignal('');
  const [mode, setMode] = createSignal<AskRoxMode>('Чат');
  const [model, setModel] = createSignal(
    props.defaultModel ?? DEFAULT_ASK_ROX_MODEL
  );
  const [lastSubmitted, setLastSubmitted] = createSignal<string | null>(null);

  const appendMention = (chip: string) => {
    setPrompt((prev) => {
      const trimmed = prev.trimEnd();
      if (!trimmed) return `${chip} `;
      if (trimmed.includes(chip)) return prev;
      return `${trimmed} ${chip} `;
    });
  };

  const handleSubmit = (event?: Event) => {
    event?.preventDefault();
    const text = prompt().trim();
    if (!text) return;
    const payload: AskRoxSubmitPayload = {
      prompt: text,
      mode: mode(),
      model: model(),
    };
    props.onSubmit?.(payload);
    setLastSubmitted(`${payload.mode} · ${payload.model}`);
    setPrompt('');
  };

  return (
    <section
      data-testid="ask-rox-widget"
      class="flex h-full min-h-[212px] flex-col rounded-xl border border-edge-muted/70 bg-surface p-3"
    >
      <div class="mb-2 flex flex-wrap items-center justify-between gap-2">
        <div class="flex items-center gap-2">
          <h2 class="text-[12px] font-semibold tracking-tight text-ink">
            Спросить Rox
          </h2>
          <div
            role="tablist"
            aria-label="Режим Rox"
            class="flex items-center rounded-lg bg-hover/70 p-0.5"
          >
            <For each={ASK_ROX_MODES}>
              {(item) => (
                <button
                  type="button"
                  role="tab"
                  aria-selected={mode() === item}
                  class={`rounded-md px-2 py-0.5 text-[10px] font-medium transition-colors ${
                    mode() === item
                      ? 'bg-surface text-ink shadow-xs'
                      : 'text-ink-muted hover:text-ink'
                  }`}
                  onClick={() => setMode(item)}
                >
                  {item}
                </button>
              )}
            </For>
          </div>
        </div>

        <label class="flex items-center gap-1 text-[10px] text-ink-extra-muted">
          <span class="sr-only">Модель</span>
          <select
            aria-label="Модель Rox"
            value={model()}
            onChange={(e) => setModel(e.currentTarget.value)}
            class="rounded-md border border-edge-muted/70 bg-hover/40 px-1.5 py-0.5 text-[10px] font-medium text-ink focus:outline-none"
          >
            <For each={ASK_ROX_MODELS}>
              {(m) => <option value={m}>{m}</option>}
            </For>
          </select>
        </label>
      </div>

      <form class="flex min-h-0 flex-1 flex-col gap-2" onSubmit={handleSubmit}>
        <textarea
          aria-label="Запрос к Rox"
          value={prompt()}
          onInput={(e) => setPrompt(e.currentTarget.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) {
              handleSubmit(e);
            }
          }}
          placeholder={`Напишите задачу для ${model()} (${mode().toLowerCase()})...`}
          class="min-h-[84px] flex-1 resize-none rounded-lg border border-edge-muted/60 bg-hover/30 px-2.5 py-2 text-[12px] leading-snug text-ink placeholder:text-ink-extra-muted focus:border-edge focus:outline-none"
        />

        <div class="flex flex-wrap items-center justify-between gap-2">
          <div class="flex flex-wrap items-center gap-1">
            <For each={ASK_ROX_MENTION_CHIPS}>
              {(chip) => (
                <button
                  type="button"
                  onClick={() => appendMention(chip)}
                  class="rounded-md border border-edge-muted/70 bg-hover/40 px-1.5 py-0.5 text-[10px] font-medium text-ink-muted transition-colors hover:bg-hover hover:text-ink"
                >
                  {chip}
                </button>
              )}
            </For>
          </div>

          <div class="flex items-center gap-2">
            <Show when={lastSubmitted()}>
              {(info) => (
                <span class="text-[10px] text-ink-extra-muted">
                  Отправлено · {info()}
                </span>
              )}
            </Show>
            <button
              type="submit"
              disabled={!prompt().trim()}
              class="rounded-lg bg-ink px-2.5 py-1 text-[11px] font-medium text-surface transition-opacity disabled:opacity-40"
            >
              Отправить
            </button>
          </div>
        </div>
      </form>
    </section>
  );
}

export type RecentSessionItem = {
  id: string;
  name: string;
  model?: string;
  updatedLabel?: string;
};

export const DEFAULT_TOP_SESSIONS_LIMIT = 7;

export const DEFAULT_RECENT_SESSIONS: RecentSessionItem[] = [
  {
    id: 's-1',
    name: 'Архитектура Bento v4',
    model: 'Rox R1 Max',
    updatedLabel: '2м',
  },
  {
    id: 's-2',
    name: 'Ревью PR #142',
    model: 'Claude Sonnet',
    updatedLabel: '18м',
  },
  {
    id: 's-3',
    name: 'Сводка по задачам недели',
    model: 'Rox R1 Max',
    updatedLabel: '1ч',
  },
  {
    id: 's-4',
    name: 'Рефакторинг поиска по Диску',
    model: 'Rox R1 Mini',
    updatedLabel: '3ч',
  },
  {
    id: 's-5',
    name: 'План релиза мобильной версии',
    model: 'GPT-5',
    updatedLabel: '5ч',
  },
  {
    id: 's-6',
    name: 'Миграция базы контактов',
    model: 'Rox R1 Max',
    updatedLabel: 'вчера',
  },
  {
    id: 's-7',
    name: 'Автоматизация дайджеста CRM',
    model: 'Rox R1 Mini',
    updatedLabel: '2д',
  },
];

export type RecentSessionsWidgetProps = {
  sessions?: RecentSessionItem[];
  limit?: number;
  onOpenSession?: (session: RecentSessionItem) => void;
};

export function RecentSessionsWidget(props: RecentSessionsWidgetProps) {
  const limit = () => props.limit ?? DEFAULT_TOP_SESSIONS_LIMIT;
  const rows = () =>
    (props.sessions ?? DEFAULT_RECENT_SESSIONS).slice(0, limit());

  return (
    <section
      data-testid="recent-sessions-widget"
      class="flex h-full min-h-[212px] flex-col rounded-xl border border-edge-muted/70 bg-surface p-3"
    >
      <div class="mb-2 flex items-center justify-between gap-2">
        <h2 class="text-[12px] font-semibold tracking-tight text-ink">
          Последние сессии · Топ {limit()}
        </h2>
        <span class="text-[10px] tabular-nums text-ink-extra-muted">
          {rows().length}
        </span>
      </div>

      <div class="flex min-h-0 flex-1 flex-col divide-y divide-edge-muted/50">
        <For each={rows()}>
          {(session, index) => (
            <button
              type="button"
              data-testid="recent-session-row"
              onClick={() => props.onOpenSession?.(session)}
              class="flex w-full items-center gap-2 py-1 text-left transition-colors hover:bg-hover/60"
            >
              <span class="w-3.5 shrink-0 text-[10px] tabular-nums text-ink-extra-muted">
                {index() + 1}
              </span>
              <span class="min-w-0 flex-1 truncate text-[11px] font-medium text-ink">
                {session.name}
              </span>
              <Show when={session.updatedLabel}>
                {(label) => (
                  <span class="shrink-0 text-[10px] tabular-nums text-ink-extra-muted">
                    {label()}
                  </span>
                )}
              </Show>
            </button>
          )}
        </For>
      </div>
    </section>
  );
}

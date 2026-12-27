import { createSignal, For, Show } from 'solid-js';

export type AskRoxWidgetProps = {
  onSubmit: (prompt: string) => void;
};

export function AskRoxWidget(props: AskRoxWidgetProps) {
  const [prompt, setPrompt] = createSignal('');

  const handleSubmit = (event: Event) => {
    event.preventDefault();
    const text = prompt().trim();
    if (!text) return;
    props.onSubmit(text);
    setPrompt('');
  };

  return (
    <section
      data-testid="ask-rox-widget"
      class="flex h-full min-h-[212px] flex-col rounded-xl border border-edge-muted/70 bg-surface p-3"
    >
      <h2 class="mb-2 text-[12px] font-semibold tracking-tight text-ink">
        Спросить Rox
      </h2>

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
          placeholder="Напишите задачу для Rox..."
          class="min-h-[84px] flex-1 resize-none rounded-lg border border-edge-muted/60 bg-hover/30 px-2.5 py-2 text-[12px] leading-snug text-ink placeholder:text-ink-extra-muted focus:border-edge focus:outline-none"
        />
        <button
          type="submit"
          disabled={!prompt().trim()}
          class="self-end rounded-lg bg-ink px-2.5 py-1 text-[11px] font-medium text-surface transition-opacity disabled:opacity-40"
        >
          Отправить
        </button>
      </form>
    </section>
  );
}

export type RecentSessionItem = {
  id: string;
  name: string;
  updatedLabel?: string;
};

export const RECENT_SESSIONS_LIMIT = 7;

export type RecentSessionsWidgetProps = {
  sessions: RecentSessionItem[];
  /** Said instead of the rows while there are none. */
  emptyLabel: string;
  onOpenSession?: (session: RecentSessionItem) => void;
};

export function RecentSessionsWidget(props: RecentSessionsWidgetProps) {
  const rows = () => props.sessions.slice(0, RECENT_SESSIONS_LIMIT);

  return (
    <section
      data-testid="recent-sessions-widget"
      class="flex h-full min-h-[212px] flex-col rounded-xl border border-edge-muted/70 bg-surface p-3"
    >
      <div class="mb-2 flex items-center justify-between gap-2">
        <h2 class="text-[12px] font-semibold tracking-tight text-ink">
          Последние сессии
        </h2>
        <span class="text-[10px] tabular-nums text-ink-extra-muted">
          {rows().length}
        </span>
      </div>

      <div class="flex min-h-0 flex-1 flex-col divide-y divide-edge-muted/50">
        <For
          each={rows()}
          fallback={
            <div class="py-2 text-[11px] text-ink-extra-muted">
              {props.emptyLabel}
            </div>
          }
        >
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

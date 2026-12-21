import { createMemo, createSignal, For, Show } from 'solid-js';
import { type BotsSpend, fetchBotsSpend } from './bot-spend';
import {
  formatUnknown,
  OwnerEmpty,
  OwnerErrorView,
  OwnerLoading,
  OwnerUnknown,
  useOwnerAdmin,
  useOwnerQuery,
} from './OwnerAdmin';

type UsageRow = {
  usage_id: number;
  occurred_at?: string;
  model?: string;
  input_tokens?: number;
  output_tokens?: number;
  cache_read_tokens?: number;
  cache_write_tokens?: number;
  cost_usd?: number | null;
  count_usage?: boolean;
  key_id?: string | null;
  account_id?: string | null;
  rox_user_id?: string | null;
  agent_account_id?: string | null;
  company_id?: number | null;
  current_company_id?: number | null;
  assignment_id?: string | null;
  manual_plan_tier?: string | null;
};

function endOfInterval(start: string, interval: '24h' | '7d' | '30d'): string {
  const base = new Date(start).getTime();
  const hours = interval === '24h' ? 24 : interval === '7d' ? 24 * 7 : 24 * 30;
  return new Date(base + hours * 3600 * 1000).toISOString();
}

type LoadBots = typeof fetchBotsSpend;

/** What bots spent on their own over the page's period, apart from the chat. */
function BotsSpendLine(props: { from: string; load: LoadBots }) {
  const owner = useOwnerAdmin();
  const window = createMemo(() => {
    if (props.from)
      return {
        from: props.from,
        until: endOfInterval(props.from, owner.interval()),
      };
    const until = new Date();
    const length =
      Date.parse(endOfInterval(until.toISOString(), owner.interval())) -
      until.getTime();
    return {
      from: new Date(until.getTime() - length).toISOString(),
      until: until.toISOString(),
    };
  });
  const result = useOwnerQuery<BotsSpend>(
    () => {
      const { from, until } = window();
      // A half-typed date asks nothing.
      return Number.isNaN(Date.parse(from))
        ? undefined
        : `bots:${from}:${until}`;
    },
    (ctx) => props.load(ctx, window())
  );

  return (
    <div>
      <dt>Боты (фоновая работа), USD</dt>
      <dd>
        <Show when={result.loading()}>
          <OwnerLoading label="Считаю расход ботов…" />
        </Show>
        <Show when={result.error()}>
          <OwnerUnknown note="Расход ботов не прочитан" />{' '}
          <button type="button" class="owner-btn" onClick={result.refetch}>
            Прочитать расход ботов ещё раз
          </button>
        </Show>
        <Show when={result.data()}>
          {(spend) => (
            <>
              <strong>{spend().usd.toFixed(4)}</strong>
              <span class="owner-note">
                {' '}
                · обращений к ИИ: {spend().calls}
                {spend().unpriced > 0
                  ? ` · без цены: ${spend().unpriced}, в сумму не вошли`
                  : ''}
              </span>
            </>
          )}
        </Show>
      </dd>
    </div>
  );
}

/**
 * Spend (U9 read side): usage ledger with filters, client-side totals and a
 * selection summary. Unknown prices stay unknown — they never collapse to 0.
 */
export function Usage(props: { search: string; loadBots?: LoadBots }) {
  const owner = useOwnerAdmin();
  const [from, setFrom] = createSignal('');
  const [model, setModel] = createSignal('');
  const [selected, setSelected] = createSignal<Set<number>>(new Set());

  const query = createMemo(() => {
    const start = from().trim();
    const body: Record<string, unknown> = { view: 'usage', limit: 100 };
    if (start) {
      body.from = start;
      body.until = endOfInterval(start, owner.interval());
    }
    if (model().trim()) body.model = model().trim();
    if (props.search.trim()) {
      // Search narrows by account, key or model depending on the entered id.
      body.search = undefined;
      const needle = props.search.trim();
      if (/^[0-9a-f-]{36}$/i.test(needle)) body.account_id = needle;
      else body.model = needle;
    }
    return body;
  });

  const result = useOwnerQuery<{
    items: UsageRow[];
    next_offset: number | null;
  }>(
    () => `spend:${JSON.stringify(query())}`,
    (ctx) =>
      owner
        .client()
        .readDomain(ctx, owner.csrf() ?? '', 'directory', query())
        .then((page) => {
          owner.setFreshness(`обновлено ${new Date().toLocaleTimeString()}`);
          return page as { items: UsageRow[]; next_offset: number | null };
        })
  );

  const rows = createMemo(() => result.data()?.items ?? []);
  const totals = createMemo(() => {
    let input = 0;
    let output = 0;
    let cost: number | null = 0;
    let unknownCost = 0;
    for (const row of rows()) {
      input += row.input_tokens ?? 0;
      output += row.output_tokens ?? 0;
      if (row.cost_usd === null || row.cost_usd === undefined) {
        cost = null;
        unknownCost += 1;
      } else if (cost !== null) {
        cost += row.cost_usd;
      }
    }
    return { input, output, cost, unknownCost, rows: rows().length };
  });
  const selection = createMemo(() => {
    const picked = rows().filter((row) => selected().has(row.usage_id));
    let cost: number | null = 0;
    let unknown = 0;
    for (const row of picked) {
      if (row.cost_usd === null || row.cost_usd === undefined) {
        cost = null;
        unknown += 1;
      } else if (cost !== null) {
        cost += row.cost_usd;
      }
    }
    return { count: picked.length, cost, unknown };
  });
  const costText = createMemo(() => {
    const cost = totals().cost;
    return cost === null ? undefined : cost.toFixed(4);
  });
  const selectionCostText = createMemo(() => {
    const cost = selection().cost;
    return cost === null ? undefined : `${cost.toFixed(4)} USD`;
  });

  const toggle = (id: number, checked: boolean) => {
    setSelected((current) => {
      const next = new Set(current);
      if (checked) next.add(id);
      else next.delete(id);
      return next;
    });
  };

  return (
    <section aria-label="Расход" class="owner-section">
      <h2>Расход</h2>
      <div class="owner-form">
        <label>
          Начало периода (ISO)
          <input
            aria-label="Начало периода"
            placeholder="2026-12-01T00:00:00Z"
            value={from()}
            onInput={(event) => setFrom(event.currentTarget.value)}
          />
        </label>
        <label>
          Модель
          <input
            aria-label="Модель"
            value={model()}
            onInput={(event) => setModel(event.currentTarget.value)}
          />
        </label>
      </div>
      <dl class="owner-kv">
        <BotsSpendLine
          from={from().trim()}
          load={props.loadBots ?? fetchBotsSpend}
        />
      </dl>
      <Show
        when={!result.loading()}
        fallback={<OwnerLoading label="Загружаю расход…" />}
      >
        <Show
          when={!result.error()}
          fallback={
            <OwnerErrorView error={result.error()!} onRetry={result.refetch} />
          }
        >
          <dl class="owner-kv">
            <div>
              <dt>Строк</dt>
              <dd>{totals().rows}</dd>
            </div>
            <div>
              <dt>Входящие токены</dt>
              <dd>{totals().input}</dd>
            </div>
            <div>
              <dt>Исходящие токены</dt>
              <dd>{totals().output}</dd>
            </div>
            <div>
              <dt>Стоимость, USD</dt>
              <dd>
                {costText() ?? (
                  <span>
                    <OwnerUnknown
                      note={`${totals().unknownCost} строк без цены — итог неизвестен, не ноль`}
                    />{' '}
                    <span class="owner-note">
                      (без цены: {totals().unknownCost})
                    </span>
                  </span>
                )}
              </dd>
            </div>
            <div>
              <dt>Выбрано</dt>
              <dd>
                {selection().count} ·{' '}
                {selectionCostText() ?? (
                  <OwnerUnknown note="Цена части выбранных строк неизвестна" />
                )}
              </dd>
            </div>
          </dl>
          <Show
            when={rows().length > 0}
            fallback={<OwnerEmpty label="Пусто: расхода за период нет" />}
          >
            <table class="owner-table">
              <thead>
                <tr>
                  <th aria-label="Выбрать">✓</th>
                  <th>Время</th>
                  <th>Модель</th>
                  <th>Вход</th>
                  <th>Выход</th>
                  <th>USD</th>
                  <th>Учётная запись</th>
                </tr>
              </thead>
              <tbody>
                <For each={rows()}>
                  {(row) => (
                    <tr>
                      <td>
                        <input
                          type="checkbox"
                          aria-label={`Выбрать строку ${row.usage_id}`}
                          checked={selected().has(row.usage_id)}
                          onChange={(event) =>
                            toggle(row.usage_id, event.currentTarget.checked)
                          }
                        />
                      </td>
                      <td>{formatUnknown(row.occurred_at)}</td>
                      <td>{row.model ?? <OwnerUnknown />}</td>
                      <td>{row.input_tokens ?? <OwnerUnknown />}</td>
                      <td>{row.output_tokens ?? <OwnerUnknown />}</td>
                      <td>
                        {row.cost_usd === null || row.cost_usd === undefined ? (
                          <OwnerUnknown note="Цена строки неизвестна" />
                        ) : (
                          row.cost_usd.toFixed(6)
                        )}
                      </td>
                      <td>
                        <code>{row.account_id ?? '—'}</code>
                      </td>
                    </tr>
                  )}
                </For>
              </tbody>
            </table>
          </Show>
          <Show
            when={
              result.data()?.next_offset !== null &&
              result.data()?.next_offset !== undefined
            }
          >
            <div class="owner-note">
              Есть ещё строки: уточните период или фильтры.
            </div>
          </Show>
        </Show>
      </Show>
    </section>
  );
}

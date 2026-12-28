import { createMemo, createSignal, For, Show } from 'solid-js';
import { z } from 'zod';
import {
  AccountPicker,
  fromLocalInput,
  MomentInput,
  PersonName,
} from './controls';
import {
  OwnerEmpty,
  OwnerErrorView,
  OwnerLoading,
  OwnerUnknown,
  useOwnerAdmin,
  useOwnerQuery,
} from './OwnerAdmin';
import { PeopleSpend } from './PeopleSpend';
import {
  formatCount,
  formatDateTime,
  formatUsd,
  OwnerNumber,
  OwnerSource,
  OwnerTime,
} from './present';

const PAGE_SIZE = 100;
const HOUR_MS = 3600 * 1000;
const INTERVAL_HOURS = { '24h': 24, '7d': 24 * 7, '30d': 24 * 30 } as const;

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

type UsagePage = {
  items: UsageRow[];
  next_offset: number | null;
  /** Names of the accounts in the rows, by account id. */
  people?: Record<
    string,
    { username?: string | null; display_name?: string | null } | undefined
  >;
};

type Period = { from: string; until: string };

/** What everyone's bots spent on their own, or why it wasn't counted. */
const BotsSpend = z.union([
  z.object({ unknown: z.string() }),
  z.object({
    cost_usd: z.number(),
    calls: z.number(),
    /** Calls whose price isn't known, so they are missing from the sum. */
    unpriced_calls: z.number(),
  }),
]);

/** What bots spent on their own over the page's period, apart from the chat. */
function BotsSpendLine(props: { period: Period }) {
  const owner = useOwnerAdmin();
  const result = useOwnerQuery(
    () => `bots:${props.period.from}:${props.period.until}`,
    async (ctx) =>
      BotsSpend.parse(
        await owner.client().readDomain(ctx, owner.csrf() ?? '', 'overview', {
          view: 'bots_spend',
          ...props.period,
        })
      )
  );
  const spent = () => {
    const found = result.data();
    return found && 'calls' in found ? found : undefined;
  };

  return (
    <div>
      <dt>Боты, фоновая работа</dt>
      <dd>
        <Show when={result.loading()}>
          <OwnerLoading label="Считаю расход ботов…" />
        </Show>
        <Show when={result.error()}>
          <OwnerUnknown label="Расход ботов не прочитан" />{' '}
          <button type="button" class="owner-btn" onClick={result.refetch}>
            Прочитать расход ботов ещё раз
          </button>
        </Show>
        <Show when={result.data() && !spent()}>
          <OwnerUnknown label="Не посчитан: запрос не уложился во время. Выберите период короче" />
        </Show>
        <Show when={spent()}>
          {(spend) => (
            <>
              <strong>{formatUsd(spend().cost_usd)}</strong>
              <span class="owner-note">
                {' '}
                · обращений к ИИ: {formatCount(spend().calls)}
                {spend().unpriced_calls > 0
                  ? ` · без цены: ${formatCount(spend().unpriced_calls)}, в сумму не вошли`
                  : ''}
              </span>
            </>
          )}
        </Show>
      </dd>
    </div>
  );
}

type Sum = { priced: number; unpriced: number; cost: number };

/** Adds up the known prices and counts the rows that have none. */
function sumCost(rows: readonly UsageRow[]): Sum {
  const sum = { priced: 0, unpriced: 0, cost: 0 };
  for (const row of rows) {
    if (row.cost_usd === null || row.cost_usd === undefined) sum.unpriced += 1;
    else {
      sum.priced += 1;
      sum.cost += row.cost_usd;
    }
  }
  return sum;
}

function Cost(props: { rows: readonly UsageRow[] }) {
  const sum = createMemo(() => sumCost(props.rows));
  return (
    <>
      <Show
        when={sum().priced > 0 || sum().unpriced === 0}
        fallback={<OwnerUnknown label="Цена неизвестна" />}
      >
        {formatUsd(sum().cost)}
      </Show>
      <Show when={sum().unpriced > 0}>
        <span class="owner-note">
          {' '}
          и ещё {formatCount(sum().unpriced)} без цены, в сумму не вошли
        </span>
      </Show>
    </>
  );
}

/**
 * Spend: the usage ledger with filters, totals of the loaded rows and of the
 * selected ones. Unknown prices stay unknown: they never collapse to 0.
 */
export function Usage(props: { search: string }) {
  const owner = useOwnerAdmin();
  const [from, setFrom] = createSignal('');
  const [model, setModel] = createSignal('');
  const [person, setPerson] = createSignal('');
  const [selected, setSelected] = createSignal<number[]>([]);
  // Pages after the first belong to one query; another filter starts over.
  const [more, setMore] = createSignal<{
    query?: object;
    pages: UsagePage[];
    failed: boolean;
  }>({ pages: [], failed: false });
  const [loadingMore, setLoadingMore] = createSignal(false);

  const period = createMemo<Period>(() => {
    const length = INTERVAL_HOURS[owner.interval()] * HOUR_MS;
    const start = fromLocalInput(from());
    const begin = start ? Date.parse(start) : Date.now() - length;
    return {
      from: new Date(begin).toISOString(),
      until: new Date(begin + length).toISOString(),
    };
  });
  const query = createMemo(() => {
    const needle = props.search.trim();
    const isId = /^[0-9a-f-]{36}$/i.test(needle);
    const account = person() || (isId ? needle : '');
    const name = model().trim() || (isId ? '' : needle);
    return {
      view: 'usage',
      limit: PAGE_SIZE,
      ...period(),
      ...(account ? { account_id: account } : {}),
      ...(name ? { model: name } : {}),
    };
  });

  const result = useOwnerQuery<UsagePage>(
    () => `spend:${JSON.stringify(query())}`,
    async (ctx) => {
      const page = await owner
        .client()
        .readDomain(ctx, owner.csrf() ?? '', 'directory', query());
      owner.setFreshness(`обновлено ${new Date().toLocaleTimeString('ru-RU')}`);
      return page as UsagePage;
    }
  );
  const pages = createMemo(() => {
    const first = result.data();
    if (!first) return [];
    return [first, ...(more().query === query() ? more().pages : [])];
  });
  const rows = createMemo(() => pages().flatMap((page) => page.items));
  const nextOffset = () => pages().at(-1)?.next_offset ?? null;
  const personOf = (id: string) =>
    pages().find((page) => page.people?.[id])?.people?.[id];
  const picked = createMemo(() =>
    rows().filter((row) => selected().includes(row.usage_id))
  );
  const total = (field: 'input_tokens' | 'output_tokens') =>
    rows().reduce((sum, row) => sum + (row[field] ?? 0), 0);

  const loadMore = async () => {
    const offset = nextOffset();
    if (offset === null || loadingMore()) return;
    const asked = query();
    const request = owner.beginRequest();
    const isStale = () =>
      request.context.signal.aborted ||
      owner.epoch() !== request.epoch ||
      query() !== asked;
    const loaded = more().query === asked ? more().pages : [];
    setLoadingMore(true);
    try {
      const page = (await owner
        .client()
        .readDomain(request.context, owner.csrf() ?? '', 'directory', {
          ...asked,
          offset,
        })) as UsagePage;
      if (!isStale()) {
        setMore({ query: asked, pages: [...loaded, page], failed: false });
      }
    } catch {
      if (!isStale()) {
        setMore({ query: asked, pages: loaded, failed: true });
      }
    } finally {
      request.finish();
      setLoadingMore(false);
    }
  };
  const toggle = (id: number, checked: boolean) =>
    setSelected((current) =>
      checked ? [...current, id] : current.filter((item) => item !== id)
    );

  return (
    <section aria-label="Расход" class="owner-section owner-stack">
      <h2>Расход</h2>
      <p>
        Период: с {formatDateTime(period().from, owner.timezone())} до{' '}
        {formatDateTime(period().until, owner.timezone())}. Длину периода задаёт
        переключатель сверху.
      </p>
      <div class="owner-form owner-form-grid">
        <MomentInput label="Начало периода" value={from()} onChange={setFrom} />
        <label>
          Модель, точное название
          <input
            aria-label="Модель"
            value={model()}
            onInput={(event) => setModel(event.currentTarget.value)}
          />
        </label>
        <AccountPicker label="Человек" value={person()} onChange={setPerson} />
      </div>
      <Show when={from() || person()}>
        <div class="owner-row-actions owner-actions-inline">
          <Show when={from()}>
            <button type="button" class="owner-btn" onClick={() => setFrom('')}>
              До текущего момента
            </button>
          </Show>
          <Show when={person()}>
            <button
              type="button"
              class="owner-btn"
              onClick={() => setPerson('')}
            >
              Все люди
            </button>
          </Show>
        </div>
      </Show>
      <dl class="owner-kv">
        <BotsSpendLine period={period()} />
      </dl>
      <PeopleSpend period={period()} />
      <h3>Отдельные обращения</h3>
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
          <dl class="owner-kv" aria-label="Итоги">
            <div>
              <dt>Обращений к моделям</dt>
              <dd>
                {formatCount(rows().length)}
                <Show when={nextOffset() !== null}>
                  <span class="owner-note">
                    {' '}
                    загружено, за период есть ещё. Итоги ниже только по
                    загруженным
                  </span>
                </Show>
              </dd>
            </div>
            <div>
              <dt>Входящие токены</dt>
              <dd>{formatCount(total('input_tokens'))}</dd>
            </div>
            <div>
              <dt>Исходящие токены</dt>
              <dd>{formatCount(total('output_tokens'))}</dd>
            </div>
            <div>
              <dt>Стоимость</dt>
              <dd>
                <Cost rows={rows()} />
              </dd>
            </div>
            <Show when={picked().length > 0}>
              <div>
                <dt>Выбрано строк: {formatCount(picked().length)}</dt>
                <dd>
                  <Cost rows={picked()} />
                </dd>
              </div>
            </Show>
          </dl>
          <Show
            when={rows().length > 0}
            fallback={
              <OwnerEmpty label="За период обращений к моделям не записано" />
            }
          >
            <div class="owner-table-scroll">
              <table class="owner-table">
                <thead>
                  <tr>
                    <th>В сумму</th>
                    <th>Время</th>
                    <th>Модель</th>
                    <th class="owner-num">Входящие токены</th>
                    <th class="owner-num">Исходящие токены</th>
                    <th class="owner-num">Стоимость</th>
                    <th>Человек</th>
                  </tr>
                </thead>
                <tbody>
                  <For each={rows()}>
                    {(row) => (
                      <tr>
                        <td>
                          <input
                            type="checkbox"
                            aria-label={`Добавить в сумму строку ${row.usage_id}`}
                            checked={selected().includes(row.usage_id)}
                            onChange={(event) =>
                              toggle(row.usage_id, event.currentTarget.checked)
                            }
                          />
                        </td>
                        <td>
                          <OwnerTime value={row.occurred_at} />
                        </td>
                        <td>{row.model ?? <OwnerUnknown />}</td>
                        <td class="owner-num">
                          <OwnerNumber value={row.input_tokens} />
                        </td>
                        <td class="owner-num">
                          <OwnerNumber value={row.output_tokens} />
                        </td>
                        <td class="owner-num">
                          {row.cost_usd === null ||
                          row.cost_usd === undefined ? (
                            <OwnerUnknown label="Цена неизвестна" />
                          ) : (
                            formatUsd(row.cost_usd)
                          )}
                        </td>
                        <td>
                          <Show
                            when={row.account_id}
                            fallback={
                              <OwnerUnknown
                                label="не связан"
                                note="Запись сделана до привязки к аккаунту"
                              />
                            }
                          >
                            {(id) => (
                              <>
                                <Show
                                  when={personOf(id())}
                                  fallback={<code>{id()}</code>}
                                >
                                  {(found) => (
                                    <>
                                      <PersonName person={found()} />
                                      <OwnerSource value={id()} />
                                    </>
                                  )}
                                </Show>{' '}
                                <button
                                  type="button"
                                  class="owner-chip"
                                  onClick={() => owner.openPerson(id())}
                                >
                                  Открыть
                                </button>
                              </>
                            )}
                          </Show>
                        </td>
                      </tr>
                    )}
                  </For>
                </tbody>
              </table>
            </div>
          </Show>
          <Show when={more().query === query() && more().failed}>
            <p role="alert" class="owner-status owner-status-error">
              Следующие строки не загрузились. Попробуйте ещё раз.
            </p>
          </Show>
          <Show when={nextOffset() !== null}>
            <div class="owner-row-actions">
              <button
                type="button"
                class="owner-btn"
                disabled={loadingMore()}
                onClick={loadMore}
              >
                {loadingMore() ? 'Загружаю…' : 'Загрузить ещё'}
              </button>
            </div>
          </Show>
        </Show>
      </Show>
    </section>
  );
}

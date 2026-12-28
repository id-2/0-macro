import { For, Match, Show, Switch } from 'solid-js';
import { match } from 'ts-pattern';
import { z } from 'zod';
import { PersonName } from './controls';
import {
  OwnerEmpty,
  OwnerErrorView,
  OwnerLoading,
  OwnerUnknown,
  useOwnerAdmin,
  useOwnerQuery,
} from './OwnerAdmin';
import { formatCount, formatUsd, OwnerNumber, OwnerTime } from './present';

const PersonSpend = z.object({
  /** `rest` adds up everyone past the end of the list, `unlinked` the calls
   *  no account can be named for. */
  kind: z.enum(['person', 'rest', 'unlinked']),
  account_id: z.string().nullable(),
  username: z.string().nullable(),
  display_name: z.string().nullable(),
  people: z.number(),
  calls: z.number(),
  input_tokens: z.number(),
  output_tokens: z.number(),
  /** Null when no call of the row has a known price. */
  cost_usd: z.number().nullable(),
  browser_usd: z.number(),
  own_key_usd: z.number(),
  unpriced_calls: z.number(),
});
type PersonSpend = z.infer<typeof PersonSpend>;

const PeopleSpendPage = z.union([
  z.object({ unknown: z.string() }),
  z.object({ read_at: z.string(), items: z.array(PersonSpend) }),
]);

function Cost(props: { row: PersonSpend }) {
  return (
    <>
      <Show
        when={props.row.cost_usd !== null || props.row.unpriced_calls === 0}
        fallback={<OwnerUnknown label="Цена неизвестна" />}
      >
        {formatUsd(props.row.cost_usd ?? 0)}
      </Show>
      <Show when={props.row.cost_usd !== null && props.row.unpriced_calls > 0}>
        <div class="owner-note">
          без цены: {formatCount(props.row.unpriced_calls)}, в сумму не вошли
        </div>
      </Show>
      <Show when={props.row.own_key_usd > 0}>
        <div class="owner-note">
          из них по своим ключам: {formatUsd(props.row.own_key_usd)}
        </div>
      </Show>
    </>
  );
}

function Who(props: { row: PersonSpend }) {
  const owner = useOwnerAdmin();
  return (
    <Show
      when={props.row.account_id}
      fallback={
        props.row.kind === 'rest' ? (
          <>Остальные люди: {formatCount(props.row.people)}</>
        ) : (
          <OwnerUnknown
            label="не связан"
            note="Записи сделаны, когда профиль не был привязан к аккаунту"
          />
        )
      }
    >
      {(id) => (
        <>
          <PersonName person={props.row} />{' '}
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
  );
}

function total(rows: readonly PersonSpend[]): PersonSpend {
  const sum = (field: (row: PersonSpend) => number) =>
    rows.reduce((all, row) => all + field(row), 0);
  return {
    kind: 'rest',
    account_id: null,
    username: null,
    display_name: null,
    people: sum((row) => row.people),
    calls: sum((row) => row.calls),
    input_tokens: sum((row) => row.input_tokens),
    output_tokens: sum((row) => row.output_tokens),
    cost_usd: rows.some((row) => row.cost_usd !== null)
      ? sum((row) => row.cost_usd ?? 0)
      : null,
    browser_usd: sum((row) => row.browser_usd),
    own_key_usd: sum((row) => row.own_key_usd),
    unpriced_calls: sum((row) => row.unpriced_calls),
  };
}

function Amounts(props: { row: PersonSpend }) {
  return (
    <>
      <td class="owner-num">
        <OwnerNumber value={props.row.calls} />
      </td>
      <td class="owner-num">
        <OwnerNumber value={props.row.input_tokens} />
      </td>
      <td class="owner-num">
        <OwnerNumber value={props.row.output_tokens} />
      </td>
      <td class="owner-num">{formatUsd(props.row.browser_usd)}</td>
      <td class="owner-num">
        <Cost row={props.row} />
      </td>
    </>
  );
}

/**
 * Who spent what over the page's period, added up on the server, so it covers
 * every call and not just the rows loaded into the ledger below.
 */
export function PeopleSpend(props: {
  period: { from: string; until: string };
}) {
  const owner = useOwnerAdmin();
  const result = useOwnerQuery(
    () => `people-spend:${props.period.from}:${props.period.until}`,
    async (ctx) =>
      PeopleSpendPage.parse(
        await owner.client().readDomain(ctx, owner.csrf() ?? '', 'overview', {
          view: 'people_spend',
          ...props.period,
        })
      )
  );
  const state = () => {
    const page = result.data();
    if (result.error()) return { kind: 'failed' } as const;
    if (!page) return { kind: 'loading' } as const;
    return 'items' in page
      ? ({ kind: 'read', page } as const)
      : ({ kind: 'tooSlow' } as const);
  };
  const read = () =>
    match(state())
      .with({ kind: 'read' }, ({ page }) => page)
      .otherwise(() => undefined);

  return (
    <section aria-label="Расход по людям" class="owner-stack">
      <h3>По людям</h3>
      <Switch fallback={<OwnerLoading label="Считаю расход по людям…" />}>
        <Match when={result.error()}>
          {(error) => (
            <OwnerErrorView error={error()} onRetry={result.refetch} />
          )}
        </Match>
        <Match when={state().kind === 'tooSlow'}>
          <OwnerUnknown label="Не посчитан: запрос не уложился во время. Выберите период короче" />
        </Match>
        <Match when={read()}>
          {(page) => (
            <Show
              when={page().items.length > 0}
              fallback={<OwnerEmpty label="За период расход не записан" />}
            >
              <div class="owner-table-scroll">
                <table class="owner-table">
                  <thead>
                    <tr>
                      <th>Человек</th>
                      <th class="owner-num">Вызовы ИИ</th>
                      <th class="owner-num">Входящие токены</th>
                      <th class="owner-num">Исходящие токены</th>
                      <th class="owner-num">Браузеры ботов</th>
                      <th class="owner-num">Стоимость, всего</th>
                    </tr>
                  </thead>
                  <tbody>
                    <For each={page().items}>
                      {(row) => (
                        <tr>
                          <td>
                            <Who row={row} />
                          </td>
                          <Amounts row={row} />
                        </tr>
                      )}
                    </For>
                  </tbody>
                  <tfoot>
                    <tr>
                      <th>Итого</th>
                      <Amounts row={total(page().items)} />
                    </tr>
                  </tfoot>
                </table>
              </div>
              <p class="owner-note">
                Посчитано <OwnerTime value={page().read_at} />. Стоимость по
                ценам моделей, это не счёт. Время работы компьютеров по людям не
                записывается.
              </p>
            </Show>
          )}
        </Match>
      </Switch>
    </section>
  );
}

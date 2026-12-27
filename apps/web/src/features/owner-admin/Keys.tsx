import { createMemo, createSignal, For, Show } from 'solid-js';
import {
  formatUnknown,
  ObjectSplit,
  OwnerEmpty,
  OwnerErrorView,
  OwnerLoading,
  OwnerUnknown,
  useOwnerAdmin,
  useOwnerQuery,
} from './OwnerAdmin';

type AccountKeys = {
  account_id: string;
  display_name?: string | null;
  handle?: string | null;
  status?: string;
  application_keys?: Array<{ id: string; label: string }>;
  key_operations?: Array<{ operation_id: string; state: string; kind: string }>;
};

type UsageRow = {
  usage_id: number;
  occurred_at?: string;
  model?: string;
  input_tokens?: number;
  output_tokens?: number;
  cost_usd?: number | null;
  key_id?: string | null;
  account_id?: string | null;
  count_usage?: boolean;
};

/**
 * Key inventory is read-only in the owner boundary: application keys are
 * issued and revoked from the cabinet, never from this console. Unsupported
 * actions stay disabled with the reason instead of pretending to work.
 */
export function Keys(props: { search: string }) {
  const owner = useOwnerAdmin();
  const accounts = useOwnerQuery<{
    items: AccountKeys[];
    next_offset: number | null;
  }>(
    () => `keys:accounts:${props.search.trim()}`,
    (ctx) =>
      owner
        .client()
        .readDomain(ctx, owner.csrf() ?? '', 'directory', {
          view: 'accounts',
          ...(props.search.trim() ? { search: props.search.trim() } : {}),
          limit: 25,
        })
        .then(
          (page) => page as { items: AccountKeys[]; next_offset: number | null }
        )
  );
  const [selected, setSelected] = createSignal<string | undefined>(undefined);

  return (
    <section aria-label="Ключи" class="owner-section">
      <h2>Ключи</h2>
      <p class="owner-note">
        Наблюдение за ключами приложений и операциями выдачи. Выдача и отзыв
        выполняются из кабинета — здесь эти действия недоступны по границе
        допуска.
      </p>
      <Show
        when={!accounts.loading()}
        fallback={<OwnerLoading label="Загружаю ключи…" />}
      >
        <Show
          when={!accounts.error()}
          fallback={
            <OwnerErrorView
              error={accounts.error()!}
              onRetry={accounts.refetch}
            />
          }
        >
          <ObjectSplit
            items={accounts.data()?.items ?? []}
            getKey={(item) => item.account_id}
            listLabel="Учётные записи"
            emptyLabel="Пусто: учётные записи не найдены"
            selectedKey={selected()}
            onSelect={setSelected}
            renderRow={(item) => (
              <div>
                <div>
                  {item.display_name ?? item.handle ?? <OwnerUnknown />}
                </div>
                <div class="owner-note">
                  ключей: {(item.application_keys ?? []).length} · операций:{' '}
                  {(item.key_operations ?? []).length}
                </div>
              </div>
            )}
            renderCard={(item) => <AccountKeysCard account={item} />}
          />
        </Show>
      </Show>
    </section>
  );
}

function AccountKeysCard(props: { account: AccountKeys }) {
  const owner = useOwnerAdmin();
  const [keyId, setKeyId] = createSignal<string | undefined>(undefined);
  const usage = useOwnerQuery<{
    items: UsageRow[];
    next_offset: number | null;
  }>(
    () => (keyId() ? `keys:usage:${keyId()}` : undefined),
    (ctx) =>
      owner
        .client()
        .readDomain(ctx, owner.csrf() ?? '', 'directory', {
          view: 'usage',
          key_id: keyId(),
          limit: 25,
        })
        .then(
          (page) => page as { items: UsageRow[]; next_offset: number | null }
        )
  );
  const totals = createMemo(() => {
    const rows = usage.data()?.items ?? [];
    let input = 0;
    let output = 0;
    let cost: number | null = 0;
    for (const row of rows) {
      input += row.input_tokens ?? 0;
      output += row.output_tokens ?? 0;
      if (row.cost_usd === null || row.cost_usd === undefined) cost = null;
      else if (cost !== null) cost += row.cost_usd;
    }
    return { input, output, cost, rows: rows.length };
  });
  const costText = createMemo(() => {
    const cost = totals().cost;
    return cost === null ? undefined : cost.toFixed(4);
  });
  return (
    <div>
      <h3>
        {props.account.display_name ?? props.account.handle ?? 'Без имени'}{' '}
        <span class="owner-note">
          <code>{props.account.account_id}</code>
        </span>
      </h3>
      <h4>Ключи приложений</h4>
      <Show
        when={(props.account.application_keys ?? []).length > 0}
        fallback={<OwnerEmpty label="Пусто: ключей нет" />}
      >
        <table class="owner-table">
          <thead>
            <tr>
              <th>Метка</th>
              <th>Идентификатор</th>
              <th>Расход</th>
            </tr>
          </thead>
          <tbody>
            <For each={props.account.application_keys ?? []}>
              {(appKey) => (
                <tr>
                  <td>{appKey.label}</td>
                  <td>
                    <code>{appKey.id}</code>
                  </td>
                  <td>
                    <button
                      type="button"
                      class="owner-btn"
                      aria-pressed={keyId() === appKey.id}
                      onClick={() =>
                        setKeyId((current) =>
                          current === appKey.id ? undefined : appKey.id
                        )
                      }
                    >
                      {keyId() === appKey.id
                        ? 'Скрыть расход'
                        : 'Показать расход'}
                    </button>
                  </td>
                </tr>
              )}
            </For>
          </tbody>
        </table>
      </Show>
      <h4>Операции выдачи</h4>
      <Show
        when={(props.account.key_operations ?? []).length > 0}
        fallback={<OwnerEmpty label="Пусто: операций нет" />}
      >
        <table class="owner-table">
          <thead>
            <tr>
              <th>Операция</th>
              <th>Состояние</th>
              <th>Вид</th>
            </tr>
          </thead>
          <tbody>
            <For each={props.account.key_operations ?? []}>
              {(operation) => (
                <tr>
                  <td>
                    <code>{operation.operation_id}</code>
                  </td>
                  <td>{operation.state}</td>
                  <td>{operation.kind}</td>
                </tr>
              )}
            </For>
          </tbody>
        </table>
      </Show>
      <button
        type="button"
        class="owner-btn"
        disabled
        title="Выдача и отзыв ключей выполняются из кабинета, а не из консоли владельца"
      >
        Выдать ключ (недоступно здесь)
      </button>
      <Show when={keyId()}>
        <h4>
          Расход по ключу <code>{keyId()}</code>
        </h4>
        <Show
          when={!usage.loading()}
          fallback={<OwnerLoading label="Считаю расход…" />}
        >
          <Show
            when={!usage.error()}
            fallback={
              <OwnerErrorView error={usage.error()!} onRetry={usage.refetch} />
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
                    <OwnerUnknown note="Цена известна не для всех строк — сумма неизвестна, не ноль" />
                  )}
                </dd>
              </div>
            </dl>
            <Show
              when={(usage.data()?.items ?? []).length > 0}
              fallback={<OwnerEmpty label="Пусто: расхода по ключу нет" />}
            >
              <table class="owner-table">
                <thead>
                  <tr>
                    <th>Время</th>
                    <th>Модель</th>
                    <th>Вход</th>
                    <th>Выход</th>
                    <th>USD</th>
                  </tr>
                </thead>
                <tbody>
                  <For each={usage.data()?.items ?? []}>
                    {(row) => (
                      <tr>
                        <td>{formatUnknown(row.occurred_at)}</td>
                        <td>{row.model ?? <OwnerUnknown />}</td>
                        <td>{row.input_tokens ?? <OwnerUnknown />}</td>
                        <td>{row.output_tokens ?? <OwnerUnknown />}</td>
                        <td>
                          {row.cost_usd === null ||
                          row.cost_usd === undefined ? (
                            <OwnerUnknown note="Цена строки неизвестна" />
                          ) : (
                            row.cost_usd.toFixed(6)
                          )}
                        </td>
                      </tr>
                    )}
                  </For>
                </tbody>
              </table>
            </Show>
          </Show>
        </Show>
      </Show>
    </div>
  );
}

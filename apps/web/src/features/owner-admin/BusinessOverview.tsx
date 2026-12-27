import { Button } from '@ui/components/Button';
import { For, type JSX, Show } from 'solid-js';
import { z } from 'zod';
import { IncidentTable } from './IncidentTable';
import {
  OwnerEmpty,
  OwnerErrorView,
  OwnerLoading,
  OwnerUnknown,
  useOwnerAdmin,
  useOwnerQuery,
} from './OwnerAdmin';
import {
  formatCompact,
  formatCount,
  formatCounted,
  formatUsd,
  OwnerNumber,
  OwnerSource,
  OwnerTime,
} from './present';
import { incidentsSchema, reasonLabel } from './service-map';

/** A block the server could not count in time arrives as `{ unknown }`. */
const block = <T extends z.ZodRawShape>(shape: T) =>
  z.union([z.object({ unknown: z.string() }), z.object(shape)]);

const usageBlock = block({
  items: z.array(
    z.object({
      name: z.string(),
      calls: z.number(),
      people: z.number(),
      input_tokens: z.number(),
      output_tokens: z.number(),
      cost_usd: z.number().nullable(),
      unpriced_calls: z.number(),
    })
  ),
  groups: z.number(),
  calls: z.number(),
  input_tokens: z.number(),
  output_tokens: z.number(),
  cost_usd: z.number().nullable(),
  unpriced_calls: z.number(),
});
type UsageBlock = Exclude<z.infer<typeof usageBlock>, { unknown: string }>;

const overviewSchema = z.object({
  window_hours: z.number(),
  since: z.string(),
  generated_at: z.string(),
  people: block({
    total: z.number(),
    active_accounts: z.number(),
    pending: z.number(),
    suspended: z.number(),
    closed: z.number(),
    created: z.number(),
    visited: z.number(),
    connected: z.number(),
    connected_within_minutes: z.number(),
    never_seen: z.number(),
    last_seen_at: z.string().nullable(),
  }),
  workspaces: block({
    active: z.number(),
    archived: z.number(),
    memberships: z.number(),
    people: z.number(),
    largest: z.array(
      z.object({
        team_id: z.string(),
        name: z.string(),
        username: z.string().nullable(),
        members: z.number(),
      })
    ),
  }),
  usernames: block({
    people: z.number(),
    teams: z.number(),
    reserved: z.number(),
    system_reserved: z.number(),
    retired: z.number(),
  }),
  models: usageBlock,
  features: usageBlock,
  incidents: incidentsSchema,
});
type Overview = z.infer<typeof overviewSchema>;

const INTERVAL_HOURS = { '24h': 24, '7d': 168, '30d': 720 } as const;
const INTERVAL_LABELS = {
  '24h': 'за 24 часа',
  '7d': 'за 7 дней',
  '30d': 'за 30 дней',
} as const;

const FEATURE_LABELS: Record<string, string> = {
  chat: 'Чат с ИИ',
  memory: 'Память',
  automation: 'Автоматизации',
  dynamic_completions_api: 'API ответов',
  chat_rename: 'Названия чатов',
  call_summary: 'Итоги звонков',
  channel_bot: 'Боты в каналах',
  ai_projection: 'Сводки (прежние)',
  ai_editing: 'Правка документов',
  import: 'Импорт',
  agent_session: 'Сессии агентов',
  agent_repository_choice: 'Выбор репозитория',
  agent_mode_choice: 'Выбор режима агента',
  agent_activity_summary: 'Статус агента',
  dictation: 'Диктовка',
  image_generation: 'Изображения',
  email_focus: 'Разбор почты',
  web_search: 'Поиск в интернете',
  non_billable_agent_session: 'Фоновые сессии агентов',
  routine_condition: 'Условия автоматизаций',
  routine_code_upgrade: 'Обновление кода автоматизаций',
  email_draft_reply: 'Черновики писем',
  email_draft_reply_free: 'Черновики писем, бесплатная модель',
  bot_background: 'Фоновая работа ботов',
};

const CALLS = ['обращение', 'обращения', 'обращений'] as const;
const PEOPLE = ['человек', 'человека', 'человек'] as const;

/** What happened in Rox over the period: people, workspaces, AI and errors. */
export function BusinessOverview() {
  const owner = useOwnerAdmin();
  const overview = useOwnerQuery<Overview>(
    () => `overview:business:${owner.interval()}`,
    async (ctx) =>
      overviewSchema.parse(
        await owner.client().readDomain(ctx, owner.csrf() ?? '', 'overview', {
          window_hours: INTERVAL_HOURS[owner.interval()],
        })
      )
  );
  const period = () => INTERVAL_LABELS[owner.interval()];

  return (
    <section aria-label="Сводка" class="owner-section owner-stack">
      <div class="owner-card-head">
        <div>
          <h2>Сводка {period()}</h2>
          <p class="owner-note">
            <Show when={overview.data()} fallback="Считаю по рабочей базе Rox.">
              {(data) => (
                <>
                  Посчитано по рабочей базе Rox{' '}
                  <OwnerTime value={data().generated_at} />. Период начинается{' '}
                  <OwnerTime value={data().since} />.
                </>
              )}
            </Show>
          </p>
        </div>
        <Button
          type="button"
          variant="secondary"
          size="sm"
          onClick={overview.refetch}
          disabled={overview.loading()}
        >
          Обновить сводку
        </Button>
      </div>
      <Show when={overview.error()}>
        {(problem) => (
          <OwnerErrorView error={problem()} onRetry={overview.refetch} />
        )}
      </Show>
      <Show when={overview.loading() && !overview.data()}>
        <OwnerLoading label="Считаю сводку…" />
      </Show>
      <Show when={overview.data()}>
        {(data) => (
          <>
            <Metrics data={data()} period={period()} />
            <div class="owner-columns">
              <LargestWorkspaces data={data()} />
              <UsageTable
                title={`Модели ${period()}`}
                nameLabel="Модель"
                block={data().models}
              />
              <UsageTable
                title={`На что расходуется ИИ ${period()}`}
                nameLabel="Функция"
                block={data().features}
                label={(name) => FEATURE_LABELS[name] ?? name}
              />
            </div>
            <Panel
              title={`Ошибки ${period()}`}
              action={
                <Button
                  type="button"
                  size="sm"
                  variant="secondary"
                  onClick={() => owner.setSection('services')}
                >
                  Состояние сервисов
                </Button>
              }
            >
              <IncidentTable incidents={data().incidents} />
            </Panel>
          </>
        )}
      </Show>
    </section>
  );
}

function Panel(props: {
  title: string;
  action?: JSX.Element;
  children: JSX.Element;
}) {
  return (
    <section class="owner-card owner-stack" aria-label={props.title}>
      <div class="owner-card-head">
        <h3>{props.title}</h3>
        {props.action}
      </div>
      {props.children}
    </section>
  );
}

function Unread(props: { reason: string }) {
  return (
    <p class="owner-note">
      <OwnerUnknown label="Нет данных." /> {reasonLabel(props.reason)}
    </p>
  );
}

/** The counted value of a block, or `undefined` when it was not counted. */
function counted<T extends object>(
  value: T
): Exclude<T, { unknown: string }> | undefined {
  return 'unknown' in value
    ? undefined
    : (value as Exclude<T, { unknown: string }>);
}

function Metric(props: {
  label: string;
  value: number | undefined;
  format?: (value: number) => string;
  children?: JSX.Element;
}) {
  return (
    <div>
      <dt>{props.label}</dt>
      <dd>
        <Show
          when={props.value !== undefined}
          fallback={
            <OwnerUnknown note="Запрос не уложился в отведённое время" />
          }
        >
          <OwnerNumber value={props.value} format={props.format} />
        </Show>
      </dd>
      <small>{props.children}</small>
    </div>
  );
}

function Metrics(props: { data: Overview; period: string }) {
  const people = () => counted(props.data.people);
  const workspaces = () => counted(props.data.workspaces);
  const usernames = () => counted(props.data.usernames);
  const models = () => counted(props.data.models);
  return (
    <dl class="owner-metrics" aria-label="Главные показатели">
      <Metric label="Аккаунты, всего" value={people()?.total}>
        <Show when={people()}>
          {(found) => (
            <>
              активны {formatCount(found().active_accounts)}, ждут подтверждения{' '}
              {formatCount(found().pending)}, приостановлены{' '}
              {formatCount(found().suspended)}, закрыты{' '}
              {formatCount(found().closed)}
            </>
          )}
        </Show>
      </Metric>
      <Metric
        label={`Новые аккаунты ${props.period}`}
        value={people()?.created}
      >
        по дате создания аккаунта
      </Metric>
      <Metric label={`Заходили ${props.period}`} value={people()?.visited}>
        <Show when={people()}>
          {(found) => (
            <>
              сейчас или недавно на связи {formatCount(found().connected)}{' '}
              <span
                title={`Отметка обновляется раз в час, поэтому учтены последние ${found().connected_within_minutes} минут`}
              >
                (точность около часа)
              </span>
              , ни разу не заходили {formatCount(found().never_seen)}
            </>
          )}
        </Show>
      </Metric>
      <Metric label="Команды и пространства" value={workspaces()?.active}>
        <Show when={workspaces()}>
          {(found) => (
            <>
              в них {formatCounted(found().people, PEOPLE)}, в архиве{' '}
              {formatCount(found().archived)}. Дата создания команды не
              записывается
            </>
          )}
        </Show>
      </Metric>
      <Metric
        label="Занятые username"
        value={(() => {
          const found = usernames();
          return found && found.people + found.teams;
        })()}
      >
        <Show when={usernames()}>
          {(found) => (
            <>
              люди {formatCount(found().people)}, команды{' '}
              {formatCount(found().teams)}, временно заняты{' '}
              {formatCount(found().reserved)}, системные{' '}
              {formatCount(found().system_reserved)}
            </>
          )}
        </Show>
      </Metric>
      <Metric
        label={`Токены ${props.period}`}
        value={(() => {
          const found = models();
          return found && found.input_tokens + found.output_tokens;
        })()}
        format={formatCompact}
      >
        <Show when={models()}>
          {(found) => (
            <>
              вход {formatCompact(found().input_tokens)}, выход{' '}
              {formatCompact(found().output_tokens)},{' '}
              {formatCounted(found().calls, CALLS)}
            </>
          )}
        </Show>
      </Metric>
    </dl>
  );
}

function LargestWorkspaces(props: { data: Overview }) {
  const owner = useOwnerAdmin();
  return (
    <Panel
      title="Самые большие команды"
      action={
        <Button
          type="button"
          size="sm"
          variant="secondary"
          onClick={() => owner.setSection('teams')}
        >
          Все команды
        </Button>
      }
    >
      <Show
        when={counted(props.data.workspaces)}
        fallback={<Unread reason="too_slow" />}
      >
        {(found) => (
          <Show
            when={found().largest.length > 0}
            fallback={<OwnerEmpty label="Команд пока нет" />}
          >
            <div class="owner-table-scroll">
              <table class="owner-table">
                <thead>
                  <tr>
                    <th>Команда</th>
                    <th class="owner-num">Участники</th>
                  </tr>
                </thead>
                <tbody>
                  <For each={found().largest}>
                    {(team) => (
                      <tr>
                        <td>
                          {team.name}
                          <Show when={team.username}>
                            {(name) => (
                              <span class="owner-note"> @{name()}</span>
                            )}
                          </Show>
                          <OwnerSource value={team.team_id} />
                        </td>
                        <td class="owner-num">{formatCount(team.members)}</td>
                      </tr>
                    )}
                  </For>
                </tbody>
              </table>
            </div>
          </Show>
        )}
      </Show>
    </Panel>
  );
}

function UsageTable(props: {
  title: string;
  nameLabel: string;
  block: Overview['models'];
  label?: (name: string) => string;
}) {
  const owner = useOwnerAdmin();
  return (
    <Panel
      title={props.title}
      action={
        <Button
          type="button"
          size="sm"
          variant="secondary"
          onClick={() => owner.setSection('spend')}
        >
          Подробный расход
        </Button>
      }
    >
      <Show when={counted(props.block)} fallback={<Unread reason="too_slow" />}>
        {(found) => (
          <Show
            when={found().items.length > 0}
            fallback={<OwnerEmpty label="Обращений к моделям не было" />}
          >
            <div class="owner-table-scroll">
              <table class="owner-table">
                <thead>
                  <tr>
                    <th>{props.nameLabel}</th>
                    <th class="owner-num">Обращения</th>
                    <th class="owner-num">Люди</th>
                    <th class="owner-num">Токены</th>
                    <th class="owner-num">Стоимость</th>
                  </tr>
                </thead>
                <tbody>
                  <For each={found().items}>
                    {(item) => (
                      <tr>
                        <td>{props.label?.(item.name) ?? item.name}</td>
                        <td class="owner-num">{formatCount(item.calls)}</td>
                        <td class="owner-num">{formatCount(item.people)}</td>
                        <td class="owner-num">
                          <OwnerNumber
                            value={item.input_tokens + item.output_tokens}
                            format={formatCompact}
                          />
                        </td>
                        <td class="owner-num">
                          <Cost
                            usd={item.cost_usd}
                            unpriced={item.unpriced_calls}
                          />
                        </td>
                      </tr>
                    )}
                  </For>
                </tbody>
              </table>
            </div>
            <UsageNote block={found()} />
          </Show>
        )}
      </Show>
    </Panel>
  );
}

function Cost(props: { usd: number | null; unpriced: number }) {
  return (
    <Show
      when={props.usd !== null}
      fallback={<OwnerUnknown label="цена неизвестна" />}
    >
      {formatUsd(props.usd ?? 0)}
      <Show when={props.unpriced > 0}>
        <span class="owner-note"> + без цены</span>
      </Show>
    </Show>
  );
}

function UsageNote(props: { block: UsageBlock }) {
  const hidden = () => props.block.groups - props.block.items.length;
  return (
    <p class="owner-note">
      Всего {formatCounted(props.block.calls, CALLS)}
      {', '}
      <Cost usd={props.block.cost_usd} unpriced={props.block.unpriced_calls} />.
      <Show when={props.block.unpriced_calls > 0}>
        {' '}
        У {formatCounted(props.block.unpriced_calls, CALLS)} нет цены, в сумму
        они не вошли.
      </Show>
      <Show when={hidden() > 0}> Не показано строк: {hidden()}.</Show> Неудачные
      обращения не записываются.
    </p>
  );
}

import {
  type Accessor,
  createMemo,
  createSignal,
  For,
  type JSX,
  Match,
  Show,
  Switch,
} from 'solid-js';
import type { OwnerReason, OwnerRequestContext } from './client';
import { AccountPicker, Pager, PersonName, ReasonSelect } from './controls';
import {
  companyStateName,
  deliveryStateName,
  invitationStateName,
  planName,
  roleName,
  subscriptionPolicyName,
} from './labels';
import {
  type CommandDraft,
  CommandRunner,
  ObjectSplit,
  OwnerEmpty,
  OwnerErrorView,
  OwnerLoading,
  type OwnerQueryResult,
  OwnerUnknown,
  useOwnerAdmin,
  useOwnerQuery,
} from './OwnerAdmin';
import { PeopleList } from './People';
import { formatCounted, OwnerSource, OwnerTime } from './present';

const PAGE_SIZE = 25;
const PEOPLE_FORMS = ['участник', 'участника', 'участников'] as const;

type DirectoryTab = 'people' | 'companies' | 'invitations' | 'teams';

// Wire rows are projected JSON; every field is optional at the boundary so a
// missing source never renders as zero/inactive.
type CompanyRow = {
  company_id: number;
  name?: string;
  status?: string;
  members?: number;
};

type InvitationRow = {
  invitation_id: string;
  display_name?: string;
  recipient?: string;
  team_id?: string | null;
  plan_tier?: string;
  account_id?: string | null;
  created_at?: string;
  ends_at?: string;
  sent_at?: string | null;
  resolved_at?: string | null;
  delivery_state?: string;
  signup_verified?: boolean;
  state?: string;
};

type TeamRow = {
  team_id: string;
  name?: string;
  archived?: boolean;
  owner_account_id?: string | null;
  owner_conflict?: boolean;
  membership_conflict?: boolean;
  member_count?: number;
};

type TeamWorkspace = {
  team_id: string;
  name?: string;
  version?: number;
  owner_account_id?: string | null;
  archived?: boolean;
  owner_conflict?: boolean;
  membership_conflict?: boolean;
  members?: Array<{
    account_id?: string | null;
    subject?: string;
    role?: string;
    agent?: boolean;
    crm_access?: boolean;
    active?: boolean;
    membership_conflict?: boolean;
  }>;
  invites?: Array<{
    invite_id: string;
    role?: string;
    created_at?: string;
    delivery?: string;
  }>;
  applications?: Array<{
    application_id: string;
    account_id?: string;
    created_at?: string;
  }>;
  channels?: Array<{
    channel_id: string;
    name?: string;
    auto_join_team?: boolean;
    published?: boolean;
  }>;
  published_channels?: Array<{
    channel_id: string;
    title?: string;
    subscription_policy?: string;
  }>;
  agents?: Array<{
    agent_id?: string;
    creator_account_id?: string | null;
    activity?: string;
    member?: boolean;
  }>;
  orphaned_jobs?: Array<{
    agent_id?: string;
    job_id?: string;
    status?: string;
  }>;
  /** Names of the accounts mentioned above, by account id. */
  people?: Record<
    string,
    { username?: string | null; display_name?: string | null } | undefined
  >;
  next_offset?: number | null;
  history?: Array<{
    account_id?: string;
    role?: string;
    version?: number;
    valid_from?: string;
    valid_until?: string | null;
    ended_version?: number | null;
  }>;
};

const TABS: readonly (readonly [DirectoryTab, string])[] = [
  ['people', 'Люди'],
  ['invitations', 'Приглашения'],
];

const TITLES = {
  people: 'Люди',
  companies: 'Компании',
  teams: 'Команды',
  spaces: 'Пространства',
} as const;

export function Directory(props: {
  search: string;
  section: keyof typeof TITLES;
}) {
  const [invitations, setInvitations] = createSignal(false);
  const tab = (): DirectoryTab => {
    if (props.section === 'spaces') return 'teams';
    if (props.section !== 'people') return props.section;
    return invitations() ? 'invitations' : 'people';
  };
  return (
    <section
      aria-label={TITLES[props.section]}
      class="owner-section owner-stack"
    >
      <h2>{TITLES[props.section]}</h2>
      <Show when={props.section === 'people'}>
        <div
          role="tablist"
          aria-label="Люди и приглашения"
          class="owner-row-actions owner-actions-inline"
        >
          <For each={TABS}>
            {([name, label]) => (
              <button
                type="button"
                role="tab"
                aria-selected={tab() === name}
                class={`owner-btn ${tab() === name ? 'owner-btn-primary' : ''}`}
                onClick={() => setInvitations(name === 'invitations')}
              >
                {label}
              </button>
            )}
          </For>
        </div>
      </Show>
      <Switch>
        <Match when={tab() === 'people'}>
          <PeopleList search={props.search} />
        </Match>
        <Match when={tab() === 'companies'}>
          <CompaniesList search={props.search} />
        </Match>
        <Match when={tab() === 'invitations'}>
          <InvitationsList search={props.search} />
        </Match>
        <Match when={tab() === 'teams'}>
          <TeamsList
            search={props.search}
            spaces={props.section === 'spaces'}
          />
        </Match>
      </Switch>
    </section>
  );
}

type Page<T> = { items: T[]; next_offset: number | null };
type PageQuery = { search?: string; limit: number; offset: number };

/** One page of a list. A new search starts from its first page. */
function usePagedList<T>(
  name: string,
  search: () => string,
  read: (ctx: OwnerRequestContext, page: PageQuery) => Promise<Page<T>>
) {
  const [page, setPage] = createSignal({ search: '', offset: 0 });
  const [selected, setSelected] = createSignal<string | undefined>(undefined);
  const needle = () => search().trim();
  const offset = () => (page().search === needle() ? page().offset : 0);
  const result = useOwnerQuery<Page<T>>(
    () => `${name}:${offset()}:${needle()}`,
    (ctx) =>
      read(ctx, {
        ...(needle() ? { search: needle() } : {}),
        limit: PAGE_SIZE,
        offset: offset(),
      })
  );
  const setOffset = (next: number) => {
    setSelected(undefined);
    setPage({ search: needle(), offset: next });
  };
  return { result, selected, setSelected, offset, setOffset };
}

function useDirectoryList<T>(view: string, search: () => string) {
  const owner = useOwnerAdmin();
  return usePagedList<T>(
    `directory:${view}`,
    search,
    async (ctx, page) =>
      (await owner.client().readDomain(ctx, owner.csrf() ?? '', 'directory', {
        view,
        ...page,
      })) as Page<T>
  );
}

function PagedSplit<T>(props: {
  list: ReturnType<typeof usePagedList<T>>;
  getKey: (item: T) => string;
  label: string;
  loading: string;
  empty: string;
  renderRow: (item: T) => JSX.Element;
  renderCard: (item: T) => JSX.Element;
}) {
  return (
    <Loaded result={props.list.result} label={props.loading}>
      {(page) => (
        <div class="owner-stack">
          <ObjectSplit
            items={page().items}
            getKey={props.getKey}
            listLabel={props.label}
            emptyLabel={props.empty}
            selectedKey={props.list.selected()}
            onSelect={props.list.setSelected}
            renderRow={props.renderRow}
            renderCard={props.renderCard}
          />
          <Pager
            offset={props.list.offset()}
            size={PAGE_SIZE}
            shown={page().items.length}
            next={page().next_offset}
            onChange={props.list.setOffset}
          />
        </div>
      )}
    </Loaded>
  );
}

function Loaded<T>(props: {
  result: OwnerQueryResult<T>;
  label: string;
  /** Gets an accessor, so a refresh updates the page without remounting it. */
  children: (data: Accessor<T>) => JSX.Element;
}) {
  return (
    <Switch>
      <Match when={props.result.loading()}>
        <OwnerLoading label={props.label} />
      </Match>
      <Match when={props.result.error()}>
        {(error) => (
          <OwnerErrorView error={error()} onRetry={props.result.refetch} />
        )}
      </Match>
      <Match when={props.result.data()}>{(data) => props.children(data)}</Match>
    </Switch>
  );
}

function Fact(props: { label: string; children: JSX.Element }) {
  return (
    <div>
      <dt>{props.label}</dt>
      <dd>{props.children}</dd>
    </div>
  );
}

/** Reads a yes/no fact; a missing one is unknown, never "no". */
function YesNo(props: { value: boolean | undefined }) {
  return (
    <Show when={props.value !== undefined} fallback={<OwnerUnknown />}>
      {props.value ? 'Да' : 'Нет'}
    </Show>
  );
}

function MemberCount(props: { value: number | undefined }) {
  return (
    <Show
      when={props.value !== undefined}
      fallback={<OwnerUnknown label="число участников неизвестно" />}
    >
      {formatCounted(props.value ?? 0, PEOPLE_FORMS)}
    </Show>
  );
}

function CompaniesList(props: { search: string }) {
  const list = useDirectoryList<CompanyRow>('companies', () => props.search);
  return (
    <PagedSplit
      list={list}
      getKey={(item) => String(item.company_id)}
      label="Компании"
      loading="Загружаю компании…"
      empty="Компаний не нашлось"
      renderRow={(item) => (
        <div>
          <div>{item.name ?? <OwnerUnknown label="Без названия" />}</div>
          <div class="owner-note">
            <CompanyState status={item.status} />
            {' · '}
            <MemberCount value={item.members} />
          </div>
        </div>
      )}
      renderCard={(item) => (
        <div class="owner-stack">
          <h3>{item.name ?? 'Без названия'}</h3>
          <dl class="owner-kv">
            <Fact label="Состояние">
              <CompanyState status={item.status} />
            </Fact>
            <Fact label="Участники">
              <MemberCount value={item.members} />
            </Fact>
            <Fact label="Номер компании">
              <code>{item.company_id}</code>
            </Fact>
          </dl>
        </div>
      )}
    />
  );
}

function CompanyState(props: { status: string | undefined }) {
  return (
    <Show
      when={props.status}
      fallback={<OwnerUnknown label="состояние неизвестно" />}
    >
      {(status) => (
        <>
          {companyStateName(status())}
          <OwnerSource value={status()} />
        </>
      )}
    </Show>
  );
}

function InvitationsList(props: { search: string }) {
  const list = useDirectoryList<InvitationRow>(
    'invitations',
    () => props.search
  );
  return (
    <PagedSplit
      list={list}
      getKey={(item) => item.invitation_id}
      label="Приглашения"
      loading="Загружаю приглашения…"
      empty="Приглашений нет"
      renderRow={(item) => (
        <div>
          <div>{item.display_name ?? item.recipient ?? <OwnerUnknown />}</div>
          <div class="owner-note">
            {item.state ? (
              invitationStateName(item.state)
            ) : (
              <OwnerUnknown label="состояние неизвестно" />
            )}
            <Show when={item.plan_tier}>
              {(tier) => <> · тариф {planName(tier())}</>}
            </Show>
          </div>
        </div>
      )}
      renderCard={(item) => (
        <InvitationCard invitation={item} onChanged={list.result.refetch} />
      )}
    />
  );
}

function InvitationCard(props: {
  invitation: InvitationRow;
  onChanged: () => void;
}) {
  const owner = useOwnerAdmin();
  const [reason, setReason] = createSignal<OwnerReason>('account_management');
  const isPending = () => props.invitation.state === 'pending';
  const draftFor = (
    action: 'resend' | 'cancel',
    label: string,
    problem: string | undefined
  ): CommandDraft => ({
    label,
    supported: !problem,
    unsupportedReason: problem,
    command: {
      command_id: '',
      reason: reason(),
      action: {
        kind: 'change',
        domain: 'directory',
        input: { action, invitation_id: props.invitation.invitation_id },
      },
    },
  });
  const resendDraft = createMemo(() =>
    draftFor(
      'resend',
      'Отправить письмо ещё раз',
      props.invitation.delivery_state === 'sending'
        ? 'Письмо ещё отправляется'
        : undefined
    )
  );
  const cancelDraft = createMemo(() =>
    draftFor('cancel', 'Отменить приглашение', undefined)
  );
  return (
    <div class="owner-stack">
      <h3>{props.invitation.display_name ?? 'Без имени'}</h3>
      <OwnerSource value={props.invitation.invitation_id} />
      <dl class="owner-kv">
        <Fact label="Почта">
          {props.invitation.recipient ?? <OwnerUnknown />}
        </Fact>
        <Fact label="Состояние">
          <Show when={props.invitation.state} fallback={<OwnerUnknown />}>
            {(state) => invitationStateName(state())}
          </Show>
        </Fact>
        <Fact label="Письмо">
          <Show
            when={props.invitation.delivery_state}
            fallback={<OwnerUnknown note="Состояние доставки неизвестно" />}
          >
            {(state) => deliveryStateName(state())}
          </Show>
          <Show when={props.invitation.sent_at}>
            {(at) => (
              <>
                {' '}
                <OwnerTime value={at()} />
              </>
            )}
          </Show>
        </Fact>
        <Fact label="Тариф по приглашению">
          <Show
            when={props.invitation.plan_tier}
            fallback={<OwnerUnknown label="не указан" />}
          >
            {(tier) => planName(tier())}
          </Show>
        </Fact>
        <Fact label="Создано">
          <OwnerTime value={props.invitation.created_at} />
        </Fact>
        <Fact label="Действует до">
          <OwnerTime value={props.invitation.ends_at} />
        </Fact>
        <Show when={props.invitation.resolved_at}>
          {(at) => (
            <Fact label="Закрыто">
              <OwnerTime value={at()} />
            </Fact>
          )}
        </Show>
        <Fact label="Регистрация подтверждена">
          <YesNo value={props.invitation.signup_verified} />
        </Fact>
      </dl>
      <Show when={props.invitation.account_id}>
        {(id) => (
          <div class="owner-row-actions owner-actions-inline">
            <button
              type="button"
              class="owner-btn"
              onClick={() => owner.openPerson(id())}
            >
              Открыть человека
            </button>
          </div>
        )}
      </Show>
      <Show
        when={isPending()}
        fallback={
          <p class="owner-note">
            Приглашение закрыто, отправить или отменить его нельзя.
          </p>
        }
      >
        <div class="owner-form">
          <ReasonSelect value={reason()} onChange={setReason} />
        </div>
        <CommandRunner
          draft={resendDraft}
          onApplied={props.onChanged}
          compact
        />
        <CommandRunner
          draft={cancelDraft}
          onApplied={props.onChanged}
          compact
        />
      </Show>
    </div>
  );
}

function TeamsList(props: { search: string; spaces?: boolean }) {
  const owner = useOwnerAdmin();
  const list = usePagedList<TeamRow>(
    'membership:teams',
    () => props.search,
    async (ctx, page) => {
      const found = (await owner
        .client()
        .readDomain(ctx, owner.csrf() ?? '', 'membership', page)) as {
        teams?: TeamRow[];
        next_offset: number | null;
      };
      return { items: found.teams ?? [], next_offset: found.next_offset };
    }
  );
  return (
    <PagedSplit
      list={list}
      getKey={(item) => item.team_id}
      label="Команды"
      loading="Загружаю команды…"
      empty="Команд не нашлось"
      renderRow={(item) => (
        <div>
          <div>{item.name ?? <OwnerUnknown label="Без названия" />}</div>
          <div class="owner-note">
            {item.archived ? 'В архиве' : 'Действует'}
            {' · '}
            <MemberCount value={item.member_count} />
            {item.owner_conflict || item.membership_conflict
              ? ' · состав требует проверки'
              : ''}
            <OwnerSource value={item.team_id} />
          </div>
        </div>
      )}
      renderCard={(item) => (
        <TeamCard teamId={item.team_id} spaces={props.spaces} />
      )}
    />
  );
}

function TeamCard(props: { teamId: string; spaces?: boolean }) {
  const owner = useOwnerAdmin();
  const [page, setPage] = createSignal({ team: '', offset: 0 });
  const offset = () => (page().team === props.teamId ? page().offset : 0);
  const detail = useOwnerQuery<TeamWorkspace>(
    () => `membership:workspace:${props.teamId}:${offset()}`,
    async (ctx) =>
      (await owner.client().readDomain(ctx, owner.csrf() ?? '', 'membership', {
        team_id: props.teamId,
        limit: PAGE_SIZE,
        offset: offset(),
      })) as TeamWorkspace
  );
  return (
    <Loaded result={detail} label="Загружаю команду…">
      {(team) => (
        <div class="owner-stack">
          <h3>{team().name ?? 'Без названия'}</h3>
          <OwnerSource value={team().team_id} />
          <Show when={team().owner_conflict || team().membership_conflict}>
            <div role="alert" class="owner-status owner-status-error">
              {team().owner_conflict
                ? 'У команды не определён владелец.'
                : 'Записи о составе команды противоречат друг другу.'}{' '}
              Проверьте участников, прежде чем что-то менять.
            </div>
          </Show>
          <dl class="owner-kv">
            <Fact label="Состояние">
              {team().archived ? 'В архиве' : 'Действует'}
            </Fact>
            <Fact label="Владелец">
              <AccountName team={team()} accountId={team().owner_account_id} />
            </Fact>
          </dl>
          <Show
            when={props.spaces}
            fallback={
              <TeamPeople
                team={team()}
                teamId={props.teamId}
                onChanged={detail.refetch}
              />
            }
          >
            <TeamSpaces team={team()} />
          </Show>
          <Pager
            offset={offset()}
            size={PAGE_SIZE}
            shown={
              (props.spaces ? team().channels : team().members)?.length ?? 0
            }
            next={team().next_offset}
            onChange={(next) => setPage({ team: props.teamId, offset: next })}
          />
        </div>
      )}
    </Loaded>
  );
}

function AccountName(props: {
  team: TeamWorkspace;
  accountId: string | null | undefined;
}) {
  const owner = useOwnerAdmin();
  return (
    <Show
      when={props.accountId}
      fallback={<OwnerUnknown label="не определён" />}
    >
      {(id) => (
        <>
          <Show when={props.team.people?.[id()]} fallback={<code>{id()}</code>}>
            {(person) => (
              <>
                <PersonName person={person()} />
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
  );
}

function TeamPeople(props: {
  team: TeamWorkspace;
  teamId: string;
  onChanged: () => void;
}) {
  return (
    <>
      <h4>Участники</h4>
      <Show
        when={(props.team.members ?? []).length > 0}
        fallback={<OwnerEmpty label="Участников нет" />}
      >
        <div class="owner-table-scroll">
          <table class="owner-table">
            <thead>
              <tr>
                <th>Участник</th>
                <th>Роль</th>
                <th>Аккаунт действует</th>
              </tr>
            </thead>
            <tbody>
              <For each={props.team.members ?? []}>
                {(member) => (
                  <tr>
                    <td>
                      <Show
                        when={!member.agent}
                        fallback={
                          <>
                            Агент
                            <OwnerSource value={member.subject} />
                          </>
                        }
                      >
                        <AccountName
                          team={props.team}
                          accountId={member.account_id}
                        />
                      </Show>
                      {member.membership_conflict ? ' · требует проверки' : ''}
                    </td>
                    <td>
                      {member.role ? roleName(member.role) : <OwnerUnknown />}
                    </td>
                    <td>
                      <YesNo value={member.active ?? undefined} />
                    </td>
                  </tr>
                )}
              </For>
            </tbody>
          </table>
        </div>
      </Show>
      <h4>Заявки на вступление</h4>
      <For
        each={props.team.applications ?? []}
        fallback={<OwnerEmpty label="Заявок нет" />}
      >
        {(application) => (
          <ApplicationReview
            team={props.team}
            teamId={props.teamId}
            applicationId={application.application_id}
            accountId={application.account_id}
            createdAt={application.created_at}
            onChanged={props.onChanged}
          />
        )}
      </For>
      <AddMember
        teamId={props.teamId}
        archived={props.team.archived ?? false}
        onChanged={props.onChanged}
      />
    </>
  );
}

const MEMBER_ROLES = ['member', 'admin'] as const;

function AddMember(props: {
  teamId: string;
  archived: boolean;
  onChanged: () => void;
}) {
  const [reason, setReason] = createSignal<OwnerReason>('access_review');
  const [accountId, setAccountId] = createSignal('');
  const [role, setRole] = createSignal<(typeof MEMBER_ROLES)[number]>('member');
  const problem = () => {
    if (props.archived) return 'Команда в архиве';
    return accountId() ? undefined : 'Найдите и выберите человека';
  };
  const draft = createMemo<CommandDraft>(() => ({
    label: 'Проверить добавление',
    supported: !problem(),
    unsupportedReason: problem(),
    command: {
      command_id: '',
      reason: reason(),
      action: {
        kind: 'change',
        domain: 'membership',
        input: {
          action: 'add_member',
          team_id: props.teamId,
          account_id: accountId(),
          role: role(),
        },
      },
    },
  }));
  return (
    <>
      <h4>Добавить участника</h4>
      <p class="owner-note">
        Человек сразу получит доступ ко всему, что открыто команде.
      </p>
      <div class="owner-form">
        <AccountPicker
          label="Кого добавить"
          value={accountId()}
          onChange={setAccountId}
        />
        <label>
          Роль
          <select
            aria-label="Роль"
            value={role()}
            onChange={(event) =>
              setRole(
                event.currentTarget.value === 'admin' ? 'admin' : 'member'
              )
            }
          >
            <For each={MEMBER_ROLES}>
              {(name) => <option value={name}>{roleName(name)}</option>}
            </For>
          </select>
        </label>
        <ReasonSelect value={reason()} onChange={setReason} />
      </div>
      <CommandRunner draft={draft} onApplied={props.onChanged} compact />
    </>
  );
}

function TeamSpaces(props: { team: TeamWorkspace }) {
  return (
    <>
      <h4>Каналы</h4>
      <Show
        when={(props.team.channels ?? []).length > 0}
        fallback={<OwnerEmpty label="Каналов нет" />}
      >
        <div class="owner-table-scroll">
          <table class="owner-table">
            <thead>
              <tr>
                <th>Канал</th>
                <th>Опубликован</th>
              </tr>
            </thead>
            <tbody>
              <For each={props.team.channels ?? []}>
                {(channel) => (
                  <tr>
                    <td>
                      {channel.name ?? <OwnerUnknown label="Без названия" />}
                      <OwnerSource value={channel.channel_id} />
                    </td>
                    <td>
                      <YesNo value={channel.published} />
                    </td>
                  </tr>
                )}
              </For>
            </tbody>
          </table>
        </div>
      </Show>
      <h4>Опубликованные пространства</h4>
      <Show
        when={(props.team.published_channels ?? []).length > 0}
        fallback={<OwnerEmpty label="Опубликованных пространств нет" />}
      >
        <div class="owner-table-scroll">
          <table class="owner-table">
            <thead>
              <tr>
                <th>Пространство</th>
                <th>Кто может подписаться</th>
              </tr>
            </thead>
            <tbody>
              <For each={props.team.published_channels ?? []}>
                {(space) => (
                  <tr>
                    <td>
                      {space.title ?? <OwnerUnknown label="Без названия" />}
                      <OwnerSource value={space.channel_id} />
                    </td>
                    <td>
                      {space.subscription_policy ? (
                        subscriptionPolicyName(space.subscription_policy)
                      ) : (
                        <OwnerUnknown />
                      )}
                    </td>
                  </tr>
                )}
              </For>
            </tbody>
          </table>
        </div>
      </Show>
    </>
  );
}

function ApplicationReview(props: {
  team: TeamWorkspace;
  teamId: string;
  applicationId: string;
  accountId?: string;
  createdAt?: string;
  onChanged: () => void;
}) {
  const [reason, setReason] = createSignal<OwnerReason>('access_review');
  const makeDraft = (approve: boolean): CommandDraft => ({
    label: approve ? 'Принять' : 'Отклонить',
    supported: true,
    command: {
      command_id: '',
      reason: reason(),
      action: {
        kind: 'change',
        domain: 'membership',
        input: {
          action: 'review_application',
          team_id: props.teamId,
          application_id: props.applicationId,
          approve,
        },
      },
    },
  });
  return (
    <div class="owner-preview">
      <div>
        <AccountName team={props.team} accountId={props.accountId} />
        <div class="owner-note">
          подана <OwnerTime value={props.createdAt} />
          <OwnerSource value={props.applicationId} />
        </div>
      </div>
      <ReasonSelect value={reason()} onChange={setReason} />
      <div class="owner-row-actions">
        <CommandRunner
          draft={() => makeDraft(true)}
          onApplied={props.onChanged}
          compact
        />
        <CommandRunner
          draft={() => makeDraft(false)}
          onApplied={props.onChanged}
          compact
        />
      </div>
    </div>
  );
}

import { compactAge } from '@app/features/agents-view/core/format-age';
import {
  createPersistedComposerDraft,
  HOME_CONVERSATION_DRAFT_KEY,
} from '@app/features/agents-view/primitives/composer-draft';
import { createAgentRosterSource } from '@app/features/agents-view/queries/agent-roster-source';
import { startPendingSession } from '@app/features/block-agent/context/pending-session';
import { HomeBrief } from '@app/features/daily-brief/home-brief';
import {
  driveFolderContent,
  drivePinsContent,
} from '@app/features/drive-view/drive-hosted-content';
import { useOpenFeedPage } from '@app/features/feed/context/feed-context';
import { FeedWidget } from '@app/features/feed/FeedWidget';
import { openEntityInSplitFromUnifiedList } from '@app/features/next-soup/utils';
import {
  tasksTabSearch,
  tasksTabSearchCodec,
} from '@app/features/tasks-view/tasks-tab-search';
import { formatLocale, t } from '@app/lib/i18n';
import { createSearchParams } from '@app/lib/split-router';
import { globalSplitManager } from '@app/signal/splitLayout';
import {
  favoriteSplitContent,
  useFavoriteDisplayName,
} from '@app/util/favorites';
import { navigateToSidebarView } from '@components/app/app-sidebar/sidebar';
import { useSplitLayout } from '@components/app/split-layout/layout';
import { toast } from '@core/component/Toast/Toast';
import { useSettingsState } from '@core/constant/SettingsState';
import { useUserId } from '@core/context/user';
import { getDisplayName, tryRoxId } from '@core/user';
import { fireAndForget } from '@core/util/fireAndForget';
import { useOpenDirectMessage } from '@core/util/open-direct-message';
import { type EntityData, getTaskDueDate, isTaskEntity } from '@entity';
import type { TaskEntityWithProperties } from '@entity/types/entity';
import {
  formatStorageBytes,
  useUserQuotaQuery,
} from '@queries/auth/user-quota';
import { useDrivePins } from '@queries/favorites/drive-pins';
import { queryReadyGate } from '@queries/gate';
import {
  useHarnessesQuery,
  useHarnessRoundTrip,
} from '@queries/harnesses/harnesses';
import { useTeamPresenceQuery } from '@queries/team/activity';
import { useCurrentTeamQuery } from '@queries/team/teams';
import type { SoupInitialInput } from '@service-storage/graphql/generated/graphql';
import { Tabs } from '@ui';
import { createMemo, mapArray } from 'solid-js';
import { match, P } from 'ts-pattern';
import { conversationState } from '../agents-view/core/conversation-state';
import { HomeBentoView } from './bento/HomeBentoView';
import {
  type HomeWidgetAction,
  HomeWidgetFrame,
  HomeWidgetList,
} from './bento/HomeWidgetFrame';
import type { HomeListItem, HomeListState, HomeWidgetId } from './bento/types';
import { AskRoxWidget } from './bento/widgets/AskRoxWidget';
import {
  ShortcutsWidget,
  VideoLessonsWidget,
} from './bento/widgets/LearningWidgets';
import {
  type HomeIndicator,
  type RoxdMachine,
  StatusWidget,
} from './bento/widgets/StatusWidget';
import { byPresence } from './core/team-online';
import { type HomePageId, homePageSearch } from './home-page-search';
import { HOME_BENTO_INPUT } from './queries/home-bento-query';
import {
  HOME_AGENTS_MAIL_INPUT,
  HOME_CHATS_INPUT,
  HOME_CRM_INPUT,
  HOME_DATABASES_INPUT,
  HOME_FILES_INPUT,
  HOME_MEETINGS_INPUT,
  HOME_SESSIONS_INPUT,
} from './queries/home-widget-inputs';
import {
  type HomeEntities,
  useHomeEntities,
  useMyOpenTasks,
} from './queries/use-home-lists';

const LIST_ROWS = 6;
const ACTIVITY_ROWS = 12;

const isSession = (entity: EntityData) =>
  entity.type === 'agent_session' || entity.type === 'chat';
const isFile = (entity: EntityData) =>
  entity.type === 'document' && !isTaskEntity(entity);
const isChannel = (entity: EntityData) => entity.type === 'channel';
const isDatabase = (entity: EntityData) => entity.type === 'database';
const isSessionOrEmail = (entity: EntityData) =>
  entity.type === 'agent_session' || entity.type === 'email';
const isCrmRecord = (entity: EntityData) =>
  entity.type === 'crm_company' || entity.type === 'crm_contact';
const isMeetingOrCall = (entity: EntityData) =>
  entity.type === 'calendar_event' || entity.type === 'call';
const isNamed = (entity: EntityData) => Boolean(entity.name);

function entityAge(entity: EntityData): string | undefined {
  const time = entity.updatedAt ? new Date(entity.updatedAt).getTime() : 0;
  return compactAge(time || 0, Date.now(), formatLocale()) || undefined;
}

function dueDate(entity: EntityData): string | undefined {
  const due = getTaskDueDate(entity as TaskEntityWithProperties);
  return due
    ? new Intl.DateTimeFormat(formatLocale(), {
        day: 'numeric',
        month: 'short',
      }).format(new Date(due))
    : undefined;
}

function sessionBadge(entity: EntityData): string | undefined {
  if (entity.type !== 'agent_session') return undefined;
  return match(conversationState(entity.status, entity.turnState))
    .with('starting', 'working', () => t('home.sessionWorking'))
    .with('waiting', () => t('home.sessionWaiting'))
    .with('dormant', () => undefined)
    .exhaustive();
}

const kindBadge = (entity: EntityData): string | undefined =>
  match(entity.type)
    .with('agent_session', () => t('home.badgeAgent'))
    .with('email', () => t('home.badgeEmail'))
    .with('crm_company', () => t('home.badgeCompany'))
    .with('crm_contact', () => t('home.badgeContact'))
    .with('calendar_event', () => t('home.badgeMeeting'))
    .with('call', () => t('home.badgeCall'))
    .otherwise(() => undefined);

function useHomeNavigation() {
  const layout = useSplitLayout();
  const openSection = (
    viewId: string,
    search?: Parameters<typeof navigateToSidebarView>[0]['search']
  ) => {
    navigateToSidebarView({
      viewId,
      search,
      shiftKey: false,
      openWithSplit: layout.openWithSplit,
      referredFrom: 'sidebar',
    });
  };
  return {
    openContent: layout.openWithSplit,
    openSection,
    openEntity: (entity: EntityData) =>
      fireAndForget(
        openEntityInSplitFromUnifiedList(entity, {}),
        'home-open-entity'
      ),
    /** The open tasks of the viewer: the set the task widget counts. */
    openMyTasks: () =>
      openSection('tasks', {
        [tasksTabSearch.namespace]: tasksTabSearchCodec.serialize({
          ...tasksTabSearch.defaults,
          tab: 'my-tasks',
        }),
      }),
  };
}

type RowText = {
  badge?: (entity: EntityData) => string | undefined;
  detail?: (entity: EntityData) => string | undefined;
};

/** A list's first rows, each opening its entity. */
function createRows(
  list: HomeEntities,
  limit: number,
  open: (entity: EntityData) => void,
  text: RowText = {}
): HomeListState {
  const items = createMemo<HomeListItem[]>(() =>
    list
      .entities()
      .slice(0, limit)
      .map((entity) => ({
        id: entity.id,
        label: entity.name || t('home.untitled'),
        detail: (text.detail ?? entityAge)(entity),
        badge: text.badge?.(entity),
        onClick: () => open(entity),
      }))
  );
  return {
    get status() {
      return list.status();
    },
    get items() {
      return items();
    },
    get stale() {
      return list.stale();
    },
    get checkedAt() {
      return list.checkedAt();
    },
    retry: list.retry,
  };
}

/** A widget listing the latest entities of its kinds. */
function RecentWidget(props: {
  id: HomeWidgetId;
  input: SoupInitialInput;
  belongs: (entity: EntityData) => boolean;
  text?: RowText;
  empty: string;
  emptyAction?: HomeWidgetAction;
  actions: readonly HomeWidgetAction[];
}) {
  const navigation = useHomeNavigation();
  const list = useHomeEntities(
    () => props.input,
    () => props.belongs
  );
  const rows = createRows(list, LIST_ROWS, navigation.openEntity, props.text);
  return (
    <HomeWidgetFrame
      id={props.id}
      checkedAt={rows.checkedAt}
      actions={props.actions}
    >
      <HomeWidgetList
        state={rows}
        empty={props.empty}
        emptyAction={props.emptyAction}
      />
    </HomeWidgetFrame>
  );
}

function MyTasksWidget() {
  const navigation = useHomeNavigation();
  const tasks = useMyOpenTasks(useUserId());
  const rows = createRows(tasks, LIST_ROWS, navigation.openEntity, {
    detail: dueDate,
  });
  const meta = () => {
    const total = tasks.entities().length;
    if (total <= LIST_ROWS && !tasks.hasMore()) return undefined;
    return t(tasks.hasMore() ? 'home.countOfMore' : 'home.countOf', {
      shown: Math.min(total, LIST_ROWS),
      total,
    });
  };
  return (
    <HomeWidgetFrame
      id="my-tasks"
      meta={meta()}
      checkedAt={rows.checkedAt}
      actions={[{ label: t('home.open'), onClick: navigation.openMyTasks }]}
    >
      <HomeWidgetList
        state={rows}
        empty={t('home.tasksEmpty')}
        emptyAction={{
          label: t('home.tasksAction'),
          onClick: () => navigation.openSection('tasks'),
        }}
      />
    </HomeWidgetFrame>
  );
}

function DrivePinsWidget() {
  const navigation = useHomeNavigation();
  const drive = useDrivePins();
  const shown = createMemo(() => drive.pins().slice(0, LIST_ROWS));
  const items = mapArray(shown, (favorite): HomeListItem => {
    const name = useFavoriteDisplayName(favorite);
    return {
      id: favorite.entityId,
      get label() {
        return name();
      },
      onClick: () =>
        navigation.openContent(
          favorite.entityType === 'project'
            ? driveFolderContent(favorite.entityId)
            : favoriteSplitContent(favorite)
        ),
    };
  });
  const state: HomeListState = {
    get status() {
      if (drive.failed()) return 'error';
      return drive.loading() ? 'loading' : 'ready';
    },
    get items() {
      return items();
    },
    retry: () => fireAndForget(drive.retry(), 'home-pins-retry'),
  };
  return (
    <HomeWidgetFrame
      id="drive-pinned"
      meta={
        drive.pins().length > LIST_ROWS
          ? t('home.countOf', { shown: LIST_ROWS, total: drive.pins().length })
          : undefined
      }
      actions={[
        {
          label: t('home.open'),
          onClick: () => navigation.openContent(drivePinsContent()),
        },
      ]}
    >
      <HomeWidgetList
        state={state}
        empty={t('home.pinsEmpty')}
        emptyAction={{
          label: t('home.pinsAction'),
          onClick: () => navigation.openSection('documents'),
        }}
      />
    </HomeWidgetFrame>
  );
}

function ConnectedAskRoxWidget() {
  const navigation = useHomeNavigation();
  const userId = useUserId();
  const roster = createAgentRosterSource();
  const { draft, setDraft } = createPersistedComposerDraft(
    HOME_CONVERSATION_DRAFT_KEY,
    userId
  );

  const startChat = (prompt: string) => {
    const agent = roster.roster()[0];
    const splits = globalSplitManager();
    if (!agent || !splits) {
      // Agents opens on its composer; the message stays in the draft here.
      navigation.openSection('agents');
      return;
    }
    setDraft('');
    const id = startPendingSession({
      botId: agent.botId,
      prompt,
      userId: userId(),
      submitSurface: 'home',
      onFailure: () => {
        // Never over a message the person has started since.
        if (!draft()) setDraft(prompt);
        toast.failure(t('home.askFailed'));
      },
    });
    splits.openWithSplit(
      { type: 'agent', id },
      { activate: true, preferNewSplit: true }
    );
  };

  return (
    <AskRoxWidget
      draft={draft()}
      onDraftChange={setDraft}
      onSubmit={startChat}
    />
  );
}

function ConnectedStatusWidget() {
  const userId = useUserId();
  const { openSettings } = useSettingsState();
  const harnesses = useHarnessesQuery();
  const delayMs = useHarnessRoundTrip();
  const quota = useUserQuotaQuery();
  const tasks = useMyOpenTasks(userId);
  const sessions = useHomeEntities(
    () => HOME_SESSIONS_INPUT,
    () => isSession
  );

  const machines = createMemo<RoxdMachine[] | undefined>(() =>
    queryReadyGate(harnesses)
      ? harnesses.data
          .filter(({ access }) => access === 'owner' || access === 'user')
          .map((harness) => ({
            id: harness.id,
            name: harness.name,
            place: match(harness)
              .with({ computer_id: P.nonNullable }, () => 'cloud' as const)
              .with({ access: 'owner' }, () => 'own' as const)
              .otherwise(() => 'team' as const),
            connected: harness.connected,
            lastConnectedAt: harness.last_connected_at ?? undefined,
          }))
      : undefined
  );

  const listIndicator = (
    list: HomeEntities,
    value: () => string
  ): HomeIndicator => ({
    value: list.status() === 'ready' ? value() : undefined,
    failed: list.status() === 'error',
    checkedAt: list.checkedAt(),
  });

  const disk = (): HomeIndicator => {
    if (!queryReadyGate(quota)) return { failed: quota.isError };
    const {
      quota_bytes,
      used_bytes = 0,
      documents,
      usage_complete,
    } = quota.data;
    if (quota_bytes === undefined) return { failed: true };
    const total = formatStorageBytes(quota_bytes);
    // Files uploaded before sizes were counted are missing from the number
    // until the account is recounted, so for it this is only a lower bound.
    const undercounted = !usage_complete && documents > 0;
    const usage = () => {
      if (used_bytes === 0)
        return undercounted
          ? t('home.diskTotal', { quota: total })
          : t('home.diskUsage', { used: '0', quota: total });
      const used = formatStorageBytes(used_bytes, quota_bytes);
      return undercounted
        ? t('home.diskAtLeast', { used, quota: total })
        : t('home.diskUsage', { used, quota: total });
    };
    return {
      value: usage(),
      note: undercounted ? t('home.diskNotCounted') : undefined,
      checkedAt: new Date(quota.dataUpdatedAt),
    };
  };

  return (
    <StatusWidget
      roxd={{
        machines: machines(),
        failed: harnesses.isError,
        delayMs: delayMs(),
        checkedAt: queryReadyGate(harnesses)
          ? new Date(harnesses.dataUpdatedAt)
          : undefined,
      }}
      agents={listIndicator(sessions, () =>
        String(
          sessions
            .entities()
            .filter(
              (entity) =>
                entity.type === 'agent_session' &&
                conversationState(entity.status, entity.turnState) === 'working'
            ).length
        )
      )}
      tasks={listIndicator(
        tasks,
        () => `${tasks.entities().length}${tasks.hasMore() ? '+' : ''}`
      )}
      disk={disk()}
      onOpenRoxd={() => openSettings('Harness')}
    />
  );
}

/** The latest changes of every kind. It reads only while its panel is open. */
function ActivityDock() {
  const navigation = useHomeNavigation();
  const list = useHomeEntities(
    () => HOME_BENTO_INPUT,
    () => isNamed
  );
  const rows = createRows(list, ACTIVITY_ROWS, navigation.openEntity);
  return <HomeWidgetList state={rows} empty={t('home.activityEmpty')} />;
}

function FeedHomeWidget() {
  const openFeed = useOpenFeedPage();
  return (
    <HomeWidgetFrame
      id="feed"
      actions={[{ label: t('home.open'), onClick: openFeed }]}
    >
      <FeedWidget onOpenFeed={openFeed} />
    </HomeWidgetFrame>
  );
}

/** Who on the team is online. Agents aren't counted. */
function TeamOnlineWidget() {
  const viewerId = useUserId();
  const { openSettings } = useSettingsState();
  const openDirectMessage = useOpenDirectMessage();
  const team = useCurrentTeamQuery();
  const teamId = () => (queryReadyGate(team) ? team.data?.team.id : undefined);
  const presence = useTeamPresenceQuery(teamId);
  const people = createMemo(() =>
    queryReadyGate(presence) ? byPresence(presence.data.members) : []
  );
  const withoutTeam = () => queryReadyGate(team) && !team.data;

  const rows = mapArray(
    () => people().slice(0, LIST_ROWS),
    (person): HomeListItem => {
      const name = getDisplayName(tryRoxId(person.userId));
      const isViewer = person.userId === viewerId();
      return {
        id: person.userId,
        label: isViewer ? `${name} ${t('teamMembers.you')}` : name,
        badge: person.online ? t('home.teamOnlineNow') : undefined,
        detail:
          !person.online && person.lastSeenAt
            ? compactAge(
                new Date(person.lastSeenAt).getTime(),
                Date.now(),
                formatLocale()
              )
            : undefined,
        onClick: isViewer
          ? undefined
          : () => fireAndForget(openDirectMessage(person.userId), 'home'),
      };
    }
  );
  const checkedAt = () =>
    queryReadyGate(presence) ? new Date(presence.data.checkedAt) : undefined;
  const status = (): HomeListState['status'] => {
    if (withoutTeam() || queryReadyGate(presence)) return 'ready';
    return team.isError || presence.isError ? 'error' : 'loading';
  };
  const openMembers = () =>
    openSettings(withoutTeam() ? 'Team' : 'Team Members');

  return (
    <HomeWidgetFrame
      id="team-online"
      meta={
        people().length > 0
          ? t('home.countOf', {
              shown: people().filter(({ online }) => online).length,
              total: people().length,
            })
          : undefined
      }
      checkedAt={checkedAt()}
      actions={
        withoutTeam()
          ? undefined
          : [{ label: t('home.teamOnlineAction'), onClick: openMembers }]
      }
    >
      <HomeWidgetList
        state={{
          status: status(),
          items: rows(),
          stale: presence.isError,
          retry: () => (team.isError ? team.refetch() : presence.refetch()),
        }}
        empty={t('home.teamOnlineEmpty')}
        emptyAction={{
          label: t('home.teamOnlineEmptyAction'),
          onClick: openMembers,
        }}
      />
    </HomeWidgetFrame>
  );
}

function HomeWidget(props: { id: HomeWidgetId }) {
  const navigation = useHomeNavigation();
  const section = (viewId: string, label = t('home.open')) => ({
    label,
    onClick: () => navigation.openSection(viewId),
  });

  // A widget's id never changes, so this picks its content once.
  return match(props.id)
    .with('mac-status', () => <ConnectedStatusWidget />)
    .with('ask-rox', () => <ConnectedAskRoxWidget />)
    .with('my-tasks', () => <MyTasksWidget />)
    .with('drive-pinned', () => <DrivePinsWidget />)
    .with('feed', () => <FeedHomeWidget />)
    .with('team-online', () => <TeamOnlineWidget />)
    .with('shortcuts', () => <ShortcutsWidget />)
    .with('video-lessons', () => <VideoLessonsWidget />)
    .with('recent-sessions', (id) => (
      <RecentWidget
        id={id}
        input={HOME_SESSIONS_INPUT}
        belongs={isSession}
        text={{ badge: sessionBadge }}
        empty={t('home.sessionsEmpty')}
        emptyAction={section('agents', t('home.sessionsAction'))}
        actions={[section('agents')]}
      />
    ))
    .with('drive-recent', (id) => (
      <RecentWidget
        id={id}
        input={HOME_FILES_INPUT}
        belongs={isFile}
        empty={t('home.recentFilesEmpty')}
        emptyAction={section('documents', t('home.pinsAction'))}
        actions={[section('documents')]}
      />
    ))
    .with('team-chats', (id) => (
      <RecentWidget
        id={id}
        input={HOME_CHATS_INPUT}
        belongs={isChannel}
        empty={t('home.chatsEmpty')}
        emptyAction={section('channels', t('home.chatsAction'))}
        actions={[section('channels')]}
      />
    ))
    .with('agents-mail', (id) => (
      <RecentWidget
        id={id}
        input={HOME_AGENTS_MAIL_INPUT}
        belongs={isSessionOrEmail}
        text={{ badge: kindBadge }}
        empty={t('home.agentsMailEmpty')}
        actions={[
          section('agents', t('home.openAgents')),
          section('mail', t('home.openMail')),
        ]}
      />
    ))
    .with('pinned-bases', (id) => (
      <RecentWidget
        id={id}
        input={HOME_DATABASES_INPUT}
        belongs={isDatabase}
        empty={t('home.basesEmpty')}
        emptyAction={section('documents', t('home.pinsAction'))}
        actions={[section('documents')]}
      />
    ))
    .with('crm-pipeline', (id) => (
      <RecentWidget
        id={id}
        input={HOME_CRM_INPUT}
        belongs={isCrmRecord}
        text={{ badge: kindBadge }}
        empty={t('home.crmEmpty')}
        emptyAction={section('companies', t('home.crmAction'))}
        actions={[section('companies')]}
      />
    ))
    .with('today-calendar', (id) => (
      <RecentWidget
        id={id}
        input={HOME_MEETINGS_INPUT}
        belongs={isMeetingOrCall}
        text={{ badge: kindBadge }}
        empty={t('home.meetingsEmpty')}
        emptyAction={section('calendar', t('home.meetingsAction'))}
        actions={[section('calendar')]}
      />
    ))
    .exhaustive();
}

/** Home's pages: a grid of widgets and the daily brief. A page reads its data
 * while it is shown. */
export function HomeDashboard() {
  const [search, setSearch] = createSearchParams(homePageSearch);
  return (
    <HomeBentoView
      pages={
        <Tabs<HomePageId>
          size="sm"
          touch="segmented"
          aria-label={t('dailyBrief.pages')}
          value={search.view}
          onChange={(view) => setSearch({ view })}
          options={[
            { value: 'widgets', label: t('dailyBrief.widgets') },
            { value: 'brief', label: t('dailyBrief.tab') },
          ]}
        />
      }
      page={search.view === 'brief' ? () => <HomeBrief /> : undefined}
      renderWidget={(id) => <HomeWidget id={id} />}
      renderActivityDock={() => <ActivityDock />}
    />
  );
}

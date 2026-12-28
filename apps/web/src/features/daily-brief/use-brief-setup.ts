import { openCalendarView } from '@app/features/calendar-view/calendar-navigation';
import { useCustomersEntry } from '@app/features/crm/customers-entry';
import { openEntityInSplitFromUnifiedList } from '@app/features/next-soup/utils';
import {
  tasksTabSearch,
  tasksTabSearchCodec,
} from '@app/features/tasks-view/tasks-tab-search';
import { useFeatureFlag } from '@app/lib/analytics/posthog';
import { useNavigate } from '@app/lib/split-router';
import { externalChatRoute } from '@app/routes/routes';
import { navigateToSidebarView } from '@components/app/app-sidebar/sidebar';
import { useSplitLayout } from '@components/app/split-layout/layout';
import {
  ENABLE_CALLS,
  enableTasksReviews,
  enableWhatsappLinked,
} from '@core/constant/featureFlags';
import {
  type SettingsTab,
  useSettingsState,
} from '@core/constant/SettingsState';
import { useUserId } from '@core/context/user';
import { fireAndForget } from '@core/util/fireAndForget';
import { createCalendarOccurrenceQueryRange } from '@queries/calendar/occurrences';
import { addDays, startOfDay } from 'date-fns';
import { type Accessor, createMemo } from 'solid-js';
import type { BriefContext } from './context/brief-context';
import {
  BRIEF_SOURCE_IDS,
  type BriefSourceId,
  eventInstant,
} from './core/brief';
import { createClock } from './primitives/clock';
import { useBriefSections } from './queries/brief-sections';
import type { BriefViewProps } from './views/brief-view';

/** The section of the app that shows all of a source. */
const SOURCE_VIEWS: Record<BriefSourceId, string> = {
  tasks: 'tasks',
  meetings: 'calendar',
  mail: 'mail',
  channels: 'channels',
  external: 'external',
  agents: 'agents',
  reviews: 'reviews',
  calls: 'calls',
  documents: 'documents',
  projects: 'tasks',
  crm: 'companies',
};

const TASK_TABS = { tasks: 'my-tasks', projects: 'projects' } as const;

const isTaskTab = (source: BriefSourceId): source is keyof typeof TASK_TABS =>
  source in TASK_TABS;

/** Where the account a source reads is connected. */
const ACCOUNT_SETTINGS: Partial<Record<BriefSourceId, SettingsTab>> = {
  mail: 'Email',
  meetings: 'Calendar',
  reviews: 'GitHub',
};

/** The sources whose section this person's app has. */
function useAvailableSources(): Accessor<readonly BriefSourceId[]> {
  const customers = useCustomersEntry();
  const reviews = useFeatureFlag(enableTasksReviews);
  const external = useFeatureFlag(enableWhatsappLinked);
  return createMemo(() => {
    const missing: Partial<Record<BriefSourceId, boolean>> = {
      crm: !customers(),
      calls: !ENABLE_CALLS,
      reviews: !reviews().enabled,
      external: !external().enabled,
    };
    return BRIEF_SOURCE_IDS.filter((source) => !missing[source]);
  });
}

/**
 * The brief wired to the app: who it is for, which sources their app has, and
 * where its rows lead. `onLeave` runs when a row or a link opens something.
 */
export function useBriefSetup(
  onLeave: () => void = () => {}
): Omit<BriefViewProps, 'heading'> {
  const { openWithSplit } = useSplitLayout();
  const navigate = useNavigate();
  const { openSettings } = useSettingsState();
  const available = useAvailableSources();

  const openSource = (source: BriefSourceId) => {
    onLeave();
    navigateToSidebarView({
      viewId: SOURCE_VIEWS[source],
      search: isTaskTab(source)
        ? {
            [tasksTabSearch.namespace]: tasksTabSearchCodec.serialize({
              ...tasksTabSearch.defaults,
              tab: TASK_TABS[source],
            }),
          }
        : undefined,
      shiftKey: false,
      openWithSplit,
      referredFrom: 'sidebar',
    });
  };

  const now = createClock();
  const context: BriefContext = {
    userId: useUserId(),
    now,
    openEntity: (entity) => {
      onLeave();
      fireAndForget(
        openEntityInSplitFromUnifiedList(entity, {}),
        'daily-brief'
      );
    },
    openMeeting: ({ eventId, occurrenceKey, start, allDay }) => {
      onLeave();
      const day = startOfDay(eventInstant(start, allDay));
      openCalendarView({
        eventId,
        occurrenceKey,
        range: createCalendarOccurrenceQueryRange(day, addDays(day, 1)),
      });
    },
    openExternalChat: (chatId) => {
      onLeave();
      navigate({ route: externalChatRoute, params: { chatId } });
    },
  };

  return {
    now,
    createSections: (sources) => useBriefSections(context, sources),
    available,
    onOpenSource: openSource,
    onConnect: (source) => {
      const tab = ACCOUNT_SETTINGS[source];
      if (!tab) return openSource(source);
      onLeave();
      openSettings(tab);
    },
  };
}

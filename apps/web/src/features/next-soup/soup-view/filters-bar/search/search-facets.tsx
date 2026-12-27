import { useCalendarSearchUiFlag } from '@app/features/calendar/hooks/use-calendar-ui-flag';
import { NO_ASSIGNEE } from '@app/features/next-soup/filters';
import type {
  CallStatus,
  PropertyFilter,
  TagFilterMode,
} from '@app/features/next-soup/filters/filter-store/types';
import {
  AssigneePickerStatus,
  useAssigneePicker,
} from '@app/features/soup/assignee-picker';
import { usePosthog } from '@app/lib/analytics/posthog';
import { type TranslationKey, t } from '@app/lib/i18n';
import { EntityIcon } from '@core/component/EntityIcon';
import { UserIcon } from '@core/component/UserIcon';
import { useQuickAccess } from '@core/context/quickAccess';
import { useUserId } from '@core/context/user';
import { getDisplayName, getShownEmail } from '@core/user/displayName';
import { tryRoxId } from '@core/user/roxId';
import { useContactFilterOptions } from '@core/user/use-contact-filter-options';
import { EntityIcon as EntityIconWithAvatar } from '@entity/extractors/entity-icon';
import { PropertyValueIcon } from '@property/component/propertyValue/PropertyValueIcon';
import { PROPERTY_OPTION_IDS } from '@property/identifiers';
import { createContactResolution } from '@queries/contacts/lookup-query';
import { useContactDirectoryScope } from '@queries/contacts/use-directory';
import { type Accessor, createEffect, createMemo, type JSX } from 'solid-js';
import {
  TASK_PRIORITY_OPTIONS,
  TASK_STATUS_OPTIONS,
} from '../../../core/search-options';
import { useInboxPicker } from '../inbox-picker';
import type { SearchableOptionSourceFactory } from '../option-source';
import type { SearchableOption } from '../searchable-multi-select';
import { useTagOptions } from '../tag-filter';
import type { TagFilter } from '../tag-filter-state';
import type {
  SearchFiltersController,
  SearchIndexId,
  SearchTypeValue,
} from './search-filters-state';

export const SEARCH_INDEX_OPTIONS: {
  value: SearchIndexId;
  label: string;
  icon: () => JSX.Element;
}[] = [
  {
    value: 'channels',
    get label() {
      return t('searchOperators.typeChannel');
    },
    icon: () => (
      <EntityIcon targetType="channel" size="xs" theme="monochrome" />
    ),
  },
  {
    value: 'document-or-file',
    get label() {
      return t('searchOperators.typeDoc');
    },
    icon: () => <EntityIcon targetType="md" size="xs" theme="monochrome" />,
  },
  {
    value: 'task',
    get label() {
      return t('searchOperators.typeTask');
    },
    icon: () => <EntityIcon targetType="task" size="xs" theme="monochrome" />,
  },
  {
    value: 'email',
    get label() {
      return t('searchOperators.typeEmail');
    },
    icon: () => <EntityIcon targetType="email" size="xs" theme="monochrome" />,
  },
  {
    value: 'calls',
    get label() {
      return t('searchOperators.typeCall');
    },
    icon: () => <EntityIcon targetType="call" size="xs" theme="monochrome" />,
  },
  {
    value: 'folders',
    get label() {
      return t('searchOperators.typeFolder');
    },
    icon: () => (
      <EntityIcon targetType="project" size="xs" theme="monochrome" />
    ),
  },
  {
    value: 'agent',
    get label() {
      return t('searchOperators.typeAgent');
    },
    icon: () => <EntityIcon targetType="chat" size="xs" theme="monochrome" />,
  },
];

/**
 * Calendar is offered as a search type only where the calendar UI is enabled:
 * opening an event needs the calendar block, which the same flag gates, so a
 * disabled workspace would surface events it can't open.
 */
const CALENDAR_TYPE_OPTION: (typeof SEARCH_INDEX_OPTIONS)[number] = {
  value: 'calendar',
  get label() {
    return t('searchOperators.typeCalendar');
  },
  icon: () => <EntityIcon targetType="calendar" size="xs" theme="monochrome" />,
};

const CALL_STATUS_LABELS: Record<CallStatus, TranslationKey> = {
  ATTENDED: 'searchFilters.attended',
  MISSED: 'viewMenus.missed',
  UNATTENDED: 'viewMenus.unattended',
};

const TASK_OPTION_LABELS: Record<string, TranslationKey> = {
  [PROPERTY_OPTION_IDS.STATUS.NOT_STARTED]: 'viewMenus.notStarted',
  [PROPERTY_OPTION_IDS.STATUS.IN_PROGRESS]: 'viewMenus.inProgress',
  [PROPERTY_OPTION_IDS.STATUS.IN_REVIEW]: 'viewMenus.inReview',
  [PROPERTY_OPTION_IDS.STATUS.COMPLETED]: 'viewMenus.completed',
  [PROPERTY_OPTION_IDS.STATUS.CANCELED]: 'viewMenus.canceled',
  [PROPERTY_OPTION_IDS.PRIORITY.URGENT]: 'viewMenus.urgent',
  [PROPERTY_OPTION_IDS.PRIORITY.HIGH]: 'viewMenus.highPriority',
  [PROPERTY_OPTION_IDS.PRIORITY.MEDIUM]: 'viewMenus.mediumPriority',
  [PROPERTY_OPTION_IDS.PRIORITY.LOW]: 'viewMenus.lowPriority',
};

/** A task option as its chip and picker show it, in the interface language. */
const taskOption = (option: { id: string; label: string }) => {
  const label = TASK_OPTION_LABELS[option.id];
  return {
    id: option.id,
    label: label ? t(label) : option.label,
    icon: optionIcon(option.id),
  };
};

/** The kinds Search can narrow to in this workspace. */
export function useSearchIndexOptions() {
  const calendarSearchEnabled = useCalendarSearchUiFlag();
  return () =>
    calendarSearchEnabled()
      ? [...SEARCH_INDEX_OPTIONS, CALENDAR_TYPE_OPTION]
      : SEARCH_INDEX_OPTIONS;
}

const optionIcon = (optionId: string) => () => (
  <PropertyValueIcon optionId={optionId} class="size-3.5" />
);

export type FacetOption = {
  id: string;
  label: string;
  icon?: () => JSX.Element;
};

type FacetBase = {
  id: string;
  label: string;
  /** Display values — at least one entry; neutral state is synthesized. */
  values: Accessor<FacetOption[]>;
  isDefault: Accessor<boolean>;
  reset: () => void;
};

/** Optional any-of/all-of segment on a multi facet, à la Linear's label
 * filter. Rendered as its own dropdown segment between the facet label and
 * the values, only while `visible` (mode is meaningless under 2 values). */
export type FacetModeVM = {
  value: Accessor<TagFilterMode>;
  onSelect: (mode: TagFilterMode) => void;
  visible: Accessor<boolean>;
};

export type SearchFacetVM = FacetBase &
  (
    | {
        kind: 'single';
        options: FacetOption[];
        selectedId: Accessor<string>;
        onSelect: (id: string) => void;
      }
    | {
        kind: 'multi';
        options: Accessor<SearchableOption[]>;
        createSource?: SearchableOptionSourceFactory;
        activeIds: Accessor<string[]>;
        onChange: (ids: string[]) => void;
        placeholder: string;
        preserveOrder?: boolean;
        onOnly?: (id: string) => void;
        mode?: FacetModeVM;
        footer?: () => JSX.Element;
        onPickerOpenChange?: (open: boolean) => void;
      }
  );

/**
 * Picker for the "In" chip (channels + DMs). Used by channel-message and
 * call-record search.
 */
function useChannelPicker(): Accessor<SearchableOption[]> {
  const { useList } = useQuickAccess();
  const channels = useList('channel', 'dm').items;

  return createMemo(() =>
    channels()
      .filter((ch) => ch.data.name)
      .map((ch) => ({
        id: ch.id,
        label: ch.data.name,
        icon: () => (
          <div class="size-4">
            <EntityIconWithAvatar
              entity={ch.data}
              suppressClick
              showTooltip={false}
            />
          </div>
        ),
      }))
  );
}

/**
 * Picker for the "From" chip (people). Used by channel-message sender
 * filter and call-record speaker filter.
 */
function usePersonPicker(
  selected: Accessor<string[]>
): Accessor<SearchableOption[]> {
  const currentUserId = useUserId();
  const resolution = createContactResolution(
    useContactDirectoryScope(),
    () => ({ kind: 'ids', values: selected() }),
    () => selected().length > 0
  );
  return createMemo(() => {
    const known = new Map(
      resolution.data()?.users.map((user) => [user.id, user])
    );
    return selected().map((id) => {
      const user = known.get(id.toLowerCase());
      const roxId = tryRoxId(id);
      const name =
        user?.name ||
        (roxId ? (getShownEmail(roxId) ?? getDisplayName(roxId)) : id);
      return {
        id,
        label:
          id === currentUserId() ? t('viewMenus.contactMe', { name }) : name,
        icon: () => (
          <UserIcon
            id={id}
            name={name}
            size="sm"
            suppressClick
            showTooltip={false}
          />
        ),
      };
    });
  });
}

function singleFacet(args: {
  id: string;
  label: string;
  options: FacetOption[];
  defaultId: string;
  selectedId: Accessor<string>;
  onSelect: (id: string) => void;
}): SearchFacetVM {
  return {
    kind: 'single',
    id: args.id,
    get label() {
      return args.label;
    },
    options: args.options,
    selectedId: args.selectedId,
    onSelect: args.onSelect,
    isDefault: () => args.selectedId() === args.defaultId,
    reset: () => args.onSelect(args.defaultId),
    values: () => {
      const selected = args.selectedId();
      const option = args.options.find((o) => o.id === selected);
      return [option ?? args.options[0]];
    },
  };
}

function multiFacet(args: {
  id: string;
  label: string;
  neutralLabel: string;
  placeholder: string;
  options: Accessor<SearchableOption[]>;
  createSource?: SearchableOptionSourceFactory;
  activeIds: Accessor<string[]>;
  onChange: (ids: string[]) => void;
  mode?: FacetModeVM;
  footer?: () => JSX.Element;
}): Extract<SearchFacetVM, { kind: 'multi' }> {
  return {
    kind: 'multi',
    id: args.id,
    get label() {
      return args.label;
    },
    options: args.options,
    createSource: args.createSource,
    activeIds: args.activeIds,
    onChange: args.onChange,
    get placeholder() {
      return args.placeholder;
    },
    mode: args.mode,
    footer: args.footer,
    isDefault: () => args.activeIds().length === 0,
    reset: () => args.onChange([]),
    values: () => {
      const ids = args.activeIds();
      if (ids.length === 0) return [{ id: 'all', label: args.neutralLabel }];
      const options = args.options();
      return ids.map((id) => {
        const option = options.find((o) => o.id === id);
        return { id, label: option?.label ?? id, icon: option?.icon };
      });
    },
  };
}

/**
 * Materializes the facet registry against the controller. Each facet is
 * defined once; which ones render follows the active type. Adding a facet =
 * one definition here + its compile line in `compileSearchQuery`.
 */
export function useSearchFacets(
  controller: SearchFiltersController,
  tagOptions?: Pick<TagFilter, 'hasTags' | 'options' | 'defByOption'>
): Accessor<SearchFacetVM[]> {
  const channelOptions = useChannelPicker();

  const assigneePicker = useAssigneePicker(
    controller.taskAssignees,
    () => controller.type() === 'task'
  );
  const inboxPicker = useInboxPicker({
    selectedIds: controller.emailInbox,
    setSelectedIds: controller.setEmailInbox,
  });

  const tagSource = tagOptions ?? useTagOptions();
  const calendarSearchEnabled = useCalendarSearchUiFlag();
  const posthog = usePosthog();

  // The calendar type exists only while calendar search is enabled. If the flag
  // turns off (or a persisted search restores a calendar scope while it is off),
  // its Type option disappears and the chip falls back to "All", but the
  // compiled query would still carry the calendar seed — reset the type so the
  // displayed chip and the query agree. Wait for the flags to load first: a
  // PostHog flag reads `false` until it resolves, and resetting on that would
  // rewrite a legitimately-restored Calendar search to All before the flag
  // arrives.
  createEffect(() => {
    if (
      posthog.flagsLoaded() &&
      !calendarSearchEnabled() &&
      controller.type() === 'calendar'
    ) {
      controller.setType('all');
    }
  });

  const indexOptions = useSearchIndexOptions();
  const typeOptions = createMemo<FacetOption[]>(() => [
    { id: 'all', label: t('viewMenus.all') },
    ...indexOptions().map((o) => ({
      id: o.value,
      label: o.label,
      icon: o.icon,
    })),
  ]);

  const buildTypeFacet = () =>
    singleFacet({
      id: 'type',
      get label() {
        return t('viewMenus.type');
      },
      options: typeOptions(),
      defaultId: 'all',
      selectedId: controller.type,
      onSelect: (id) => controller.setType(id as SearchTypeValue),
    });

  const importance = singleFacet({
    id: 'importance',
    get label() {
      return t('emailViews.importance');
    },
    options: [
      {
        id: 'all',
        get label() {
          return t('viewMenus.all');
        },
      },
      {
        id: 'signal',
        get label() {
          return t('viewMenus.signal');
        },
      },
      {
        id: 'noise',
        get label() {
          return t('viewMenus.noise');
        },
      },
    ],
    defaultId: 'all',
    selectedId: () => {
      const value = controller.emailImportance();
      if (value === undefined) return 'all';
      return value ? 'signal' : 'noise';
    },
    onSelect: (id) =>
      controller.setEmailImportance(id === 'all' ? undefined : id === 'signal'),
  });

  const inbox: SearchFacetVM = {
    kind: 'multi',
    id: 'email-inbox',
    get label() {
      return t('searchFilters.inbox');
    },
    options: inboxPicker.options,
    activeIds: inboxPicker.activeIds,
    onChange: (ids) =>
      ids.length ? inboxPicker.onChange(ids) : inboxPicker.reset(),
    onOnly: inboxPicker.selectOnly,
    get placeholder() {
      return t('viewMenus.searchInboxes');
    },
    preserveOrder: true,
    isDefault: inboxPicker.isDefault,
    reset: inboxPicker.reset,
    values: () => {
      const ids = controller.emailInbox();
      if (ids === undefined)
        return [{ id: 'all', label: t('viewMenus.allInboxes') }];
      if (ids.length === 0)
        return [{ id: 'none', label: t('viewMenus.noInboxes') }];
      const options = inboxPicker.options();
      return ids.map((id) => {
        const option = options.find((o) => o.id === id);
        return { id, label: option?.label ?? id, icon: option?.icon };
      });
    },
  };

  const channelIn = multiFacet({
    id: 'channel-in',
    get label() {
      return t('searchFilters.in');
    },
    get neutralLabel() {
      return t('searchFilters.allChannels');
    },
    get placeholder() {
      return t('searchFilters.searchChannels');
    },
    options: channelOptions,
    activeIds: controller.channelIn,
    onChange: controller.setChannelIn,
  });

  const channelFrom = multiFacet({
    id: 'channel-from',
    get label() {
      return t('searchFilters.from');
    },
    get neutralLabel() {
      return t('searchFilters.anyone');
    },
    get placeholder() {
      return t('searchFilters.searchSenders');
    },
    options: usePersonPicker(controller.channelFrom),
    createSource: useContactFilterOptions,
    activeIds: controller.channelFrom,
    onChange: controller.setChannelFrom,
  });

  const callIn = multiFacet({
    id: 'call-in',
    get label() {
      return t('searchFilters.in');
    },
    get neutralLabel() {
      return t('searchFilters.allChannels');
    },
    get placeholder() {
      return t('searchFilters.searchChannels');
    },
    options: channelOptions,
    activeIds: controller.callIn,
    onChange: controller.setCallIn,
  });

  const callFrom = multiFacet({
    id: 'call-from',
    get label() {
      return t('searchFilters.from');
    },
    get neutralLabel() {
      return t('searchFilters.anyone');
    },
    get placeholder() {
      return t('searchFilters.searchSpeakers');
    },
    options: usePersonPicker(controller.callFrom),
    createSource: useContactFilterOptions,
    activeIds: controller.callFrom,
    onChange: controller.setCallFrom,
  });

  const callStatus = singleFacet({
    id: 'call-status',
    get label() {
      return t('viewMenus.status');
    },
    options: [
      {
        id: 'all',
        get label() {
          return t('viewMenus.all');
        },
      },
      ...(Object.keys(CALL_STATUS_LABELS) as CallStatus[]).map((status) => ({
        id: status,
        get label() {
          return t(CALL_STATUS_LABELS[status]);
        },
      })),
    ],
    defaultId: 'all',
    selectedId: () => controller.callStatus() ?? 'all',
    onSelect: (id) =>
      controller.setCallStatus(id === 'all' ? undefined : (id as CallStatus)),
  });

  const taskStatus = multiFacet({
    id: 'task-status',
    get label() {
      return t('viewMenus.status');
    },
    get neutralLabel() {
      return t('searchFilters.anyStatus');
    },
    get placeholder() {
      return t('searchFilters.filterByStatus');
    },
    options: () => TASK_STATUS_OPTIONS.map(taskOption),
    activeIds: controller.taskStatus,
    onChange: controller.setTaskStatus,
  });

  const taskPriority = multiFacet({
    id: 'task-priority',
    get label() {
      return t('viewMenus.priority');
    },
    get neutralLabel() {
      return t('searchFilters.anyPriority');
    },
    get placeholder() {
      return t('searchFilters.filterByPriority');
    },
    options: () => TASK_PRIORITY_OPTIONS.map(taskOption),
    activeIds: controller.taskPriority,
    onChange: controller.setTaskPriority,
  });

  const taskAssignee = multiFacet({
    id: 'task-assignee',
    get label() {
      return t('viewMenus.assignee');
    },
    get neutralLabel() {
      return t('searchFilters.anyone');
    },
    get placeholder() {
      return assigneePicker.placeholder();
    },
    options: () =>
      assigneePicker.options().filter((option) => option.id !== NO_ASSIGNEE),
    activeIds: controller.taskAssignees,
    onChange: controller.setTaskAssignees,
    footer: () => <AssigneePickerStatus picker={assigneePicker} />,
  });

  const taskCreatedBy = multiFacet({
    id: 'task-created-by',
    get label() {
      return t('viewMenus.createdBy');
    },
    get neutralLabel() {
      return t('searchFilters.anyone');
    },
    get placeholder() {
      return t('viewMenus.searchCreators');
    },
    options: usePersonPicker(controller.taskCreatedBy),
    createSource: useContactFilterOptions,
    activeIds: controller.taskCreatedBy,
    onChange: controller.setTaskCreatedBy,
  });

  const tags = multiFacet({
    id: 'tags',
    get label() {
      return t('viewMenus.tags');
    },
    get neutralLabel() {
      return t('searchFilters.anyTag');
    },
    get placeholder() {
      return t('viewMenus.filterByTag');
    },
    options: tagSource.options,
    activeIds: () => controller.tags().map((t) => t.value),
    onChange: (ids) => {
      const byOption = tagSource.defByOption();
      controller.setTags(
        ids.reduce<PropertyFilter[]>((acc, id) => {
          const propertyId = byOption.get(id);
          if (propertyId) acc.push({ propertyId, type: 'select', value: id });
          return acc;
        }, [])
      );
    },
    mode: {
      value: controller.tagMode,
      onSelect: controller.setTagMode,
      visible: () => controller.tags().length >= 2,
    },
  });

  // Tags show only where tagging applies (all/documents/tasks/emails/agents/
  // folders), and hidden when the caller has no tags defined.
  const tagFacets = (): SearchFacetVM[] => (tagSource.hasTags() ? [tags] : []);

  return createMemo(() => {
    const type = buildTypeFacet();
    switch (controller.type()) {
      case 'email':
        return inboxPicker.hasMultiple()
          ? [type, importance, inbox, ...tagFacets()]
          : [type, importance, ...tagFacets()];
      case 'channels':
        return [type, channelIn, channelFrom];
      case 'calls':
        return [type, callIn, callFrom, callStatus, ...tagFacets()];
      case 'task':
        return [
          type,
          taskStatus,
          taskPriority,
          taskAssignee,
          taskCreatedBy,
          ...tagFacets(),
        ];
      case 'document-or-file':
      case 'agent':
      case 'folders':
      case 'all':
        return [type, ...tagFacets()];
      // Calendar keyword search only for now; who/where/when facets come later.
      case 'calendar':
        return [type];
      default:
        return [type];
    }
  });
}

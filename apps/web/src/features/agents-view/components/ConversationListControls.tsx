import {
  type ListControlOption,
  ListFilterClearItem,
  ListFilterDropdown,
  type ListFilterGroup,
  ListGroupDropdown,
} from '@app/components/view-shell';
import { interfaceLanguage, t } from '@app/lib/i18n';
import ChatIcon from '@icon/system/regular/chat-circle.svg';
import CodeIcon from '@icon/system/regular/code.svg';
import GitMergeIcon from '@icon/system/regular/git-merge.svg';
import GitPullRequestIcon from '@icon/system/regular/git-pull-request.svg';
import { cn, Dropdown } from '@ui';
import { batch } from 'solid-js';
import {
  activeFilterCount,
  type ConversationFilterCategory,
  type ConversationFilters,
  type ConversationGrouping,
  type PullRequestFilter,
  type StatusFilter,
} from '../core/conversation-filters';
import type { AgentsMode } from '../core/mode';

type FilterValue = AgentsMode | StatusFilter | PullRequestFilter;

const statusDot = (class_: string) => () => (
  <span class={cn('size-1.5 rounded-full', class_)} />
);

const pullRequestIcon =
  (class_: string, merged = false) =>
  () =>
    merged ? (
      <GitMergeIcon class={cn('size-3.5', class_)} />
    ) : (
      <GitPullRequestIcon class={cn('size-3.5', class_)} />
    );

const tr = (ru: string, en: string) => (interfaceLanguage() === 'en' ? en : ru);

const TYPE_OPTIONS: ListControlOption<AgentsMode>[] = [
  {
    id: 'chat',
    get label() {
<<<<<<< HEAD
      return tr('Чат', 'Chat');
||||||| 969dd62ca1
    label: 'Chat',
=======
      return t('agentsView.typeChat');
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
    },
    icon: () => <ChatIcon class="size-3.5 text-ink-muted" />,
  },
  {
    id: 'code',
    get label() {
<<<<<<< HEAD
      return tr('Код', 'Code');
||||||| 969dd62ca1
    label: 'Code',
=======
      return t('agentsView.typeCode');
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
    },
    icon: () => <CodeIcon class="size-3.5 text-ink-muted" />,
  },
];

const STATUS_OPTIONS: ListControlOption<StatusFilter>[] = [
  {
    id: 'waiting',
    get label() {
<<<<<<< HEAD
      return tr('Ждёт вас', 'Waiting for you');
    },
    icon: statusDot('bg-warning'),
  },
  {
    id: 'working',
    get label() {
      return tr('Работает', 'Working');
    },
    icon: statusDot('bg-accent'),
  },
  {
    id: 'unread',
    get label() {
      return tr('Непрочитанные', 'Unread');
||||||| 969dd62ca1
  { id: 'waiting', label: 'Waiting for you', icon: statusDot('bg-warning') },
  { id: 'working', label: 'Working', icon: statusDot('bg-accent') },
  { id: 'unread', label: 'Unread', icon: statusDot('bg-accent') },
=======
      return t('agentsView.statusWaiting');
    },
    icon: statusDot('bg-warning'),
  },
  {
    id: 'working',
    get label() {
      return t('agentsView.statusWorking');
    },
    icon: statusDot('bg-accent'),
  },
  {
    id: 'unread',
    get label() {
      return t('agentsView.statusUnread');
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
    },
    icon: statusDot('bg-accent'),
  },
  {
    id: 'idle',
    get label() {
<<<<<<< HEAD
      return tr('Ожидает', 'Idle');
||||||| 969dd62ca1
    label: 'Idle',
=======
      return t('agentsView.statusIdle');
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
    },
    icon: () => (
      <span class="size-1.5 rounded-full border border-ink-extra-muted" />
    ),
  },
];

const PULL_REQUEST_OPTIONS: ListControlOption<PullRequestFilter>[] = [
  {
    id: 'open',
    get label() {
<<<<<<< HEAD
      return tr('Открыт', 'Open');
||||||| 969dd62ca1
  { id: 'open', label: 'Open', icon: pullRequestIcon('text-success') },
=======
      return t('agentsView.pullRequestOpen');
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
    },
    icon: pullRequestIcon('text-success'),
  },
  {
    id: 'draft',
    get label() {
<<<<<<< HEAD
      return tr('Черновик', 'Draft');
||||||| 969dd62ca1
    label: 'Draft',
=======
      return t('agentsView.pullRequestDraft');
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
    },
    icon: pullRequestIcon('text-ink-extra-muted'),
  },
  {
    id: 'merged',
    get label() {
<<<<<<< HEAD
      return tr('Влит', 'Merged');
    },
    icon: pullRequestIcon('text-note', true),
  },
  {
    id: 'closed',
    get label() {
      return tr('Закрыт', 'Closed');
||||||| 969dd62ca1
  { id: 'merged', label: 'Merged', icon: pullRequestIcon('text-note', true) },
  { id: 'closed', label: 'Closed', icon: pullRequestIcon('text-failure') },
=======
      return t('agentsView.pullRequestMerged');
    },
    icon: pullRequestIcon('text-note', true),
  },
  {
    id: 'closed',
    get label() {
      return t('agentsView.pullRequestClosed');
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
    },
    icon: pullRequestIcon('text-failure'),
  },
  {
    id: 'none',
    get label() {
<<<<<<< HEAD
      return tr('Без pull request', 'No pull request');
||||||| 969dd62ca1
    label: 'No pull request',
=======
      return t('agentsView.pullRequestNone');
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
    },
    icon: pullRequestIcon('text-ink-extra-muted'),
  },
];

const FILTER_GROUPS: ListFilterGroup<
  ConversationFilterCategory,
  FilterValue
>[] = [
  {
    id: 'type',
    get label() {
<<<<<<< HEAD
      return tr('Тип', 'Type');
    },
    options: TYPE_OPTIONS,
  },
  {
    id: 'status',
    get label() {
      return tr('Статус', 'Status');
    },
    options: STATUS_OPTIONS,
  },
  {
    id: 'pullRequest',
    get label() {
      return tr('Pull request', 'Pull request');
||||||| 969dd62ca1
  { id: 'type', label: 'Type', options: TYPE_OPTIONS },
  { id: 'status', label: 'Status', options: STATUS_OPTIONS },
  { id: 'pullRequest', label: 'Pull request', options: PULL_REQUEST_OPTIONS },
=======
      return t('agentsView.filterType');
    },
    options: TYPE_OPTIONS,
  },
  {
    id: 'status',
    get label() {
      return t('agentsView.filterStatus');
    },
    options: STATUS_OPTIONS,
  },
  {
    id: 'pullRequest',
    get label() {
      return t('agentsView.filterPullRequest');
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
    },
    options: PULL_REQUEST_OPTIONS,
  },
];

const GROUPING_OPTIONS: ListControlOption<ConversationGrouping>[] = [
  {
    id: 'none',
    get label() {
<<<<<<< HEAD
      return tr('Нет', 'None');
    },
  },
  {
    id: 'status',
    get label() {
      return tr('Статус', 'Status');
||||||| 969dd62ca1
  { id: 'none', label: 'None' },
  { id: 'status', label: 'Status' },
=======
      return t('agentsView.groupNone');
    },
  },
  {
    id: 'status',
    get label() {
      return t('agentsView.groupStatus');
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
    },
  },
];

export type ConversationListControlsProps = {
  filters: ConversationFilters;
  grouping: ConversationGrouping;
  onFilterChange: (
    category: ConversationFilterCategory,
    value: FilterValue,
    selected: boolean
  ) => void;
  onClearFilters: () => void;
  onGroupingChange: (grouping: ConversationGrouping) => void;
  /** Whether the list includes unlisted sessions: routine runs it hides by default. */
  showUnlistedRuns: boolean;
  onShowUnlistedRunsChange: (show: boolean) => void;
};

/** The Tasks-style Group and Filter menus for the conversation list. */
export function ConversationListControls(props: ConversationListControlsProps) {
  const isSelected = (
    category: ConversationFilterCategory,
    value: FilterValue
  ) => (props.filters[category] as readonly FilterValue[]).includes(value);
  const activeCount = () =>
    activeFilterCount(props.filters) + (props.showUnlistedRuns ? 1 : 0);
  const clearAll = () => {
    batch(() => {
      props.onClearFilters();
      props.onShowUnlistedRunsChange(false);
    });
  };

  return (
    <div class="flex shrink-0 items-center">
      <ListGroupDropdown
<<<<<<< HEAD
        label={tr('Группировка диалогов', 'Group conversations')}
||||||| 969dd62ca1
        label="Group conversations"
=======
        label={t('agentsView.groupConversations')}
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
        class="size-(--sidebar-control-size)"
        value={props.grouping}
        options={GROUPING_OPTIONS}
        onChange={props.onGroupingChange}
      />
      <ListFilterDropdown
<<<<<<< HEAD
        label={tr('Фильтр диалогов', 'Filter conversations')}
||||||| 969dd62ca1
        label="Filter conversations"
=======
        label={t('agentsView.filterConversations')}
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
        size={activeCount() ? 'xs' : undefined}
        class={activeCount() ? undefined : 'size-(--sidebar-control-size)'}
        activeCount={activeCount()}
        groups={FILTER_GROUPS}
        isSelected={isSelected}
        selectedIds={(group) => props.filters[group]}
        onSelectionChange={props.onFilterChange}
        footer={
          <>
            <Dropdown.Group>
              <Dropdown.CheckboxItem
                closeOnSelect
                checked={props.showUnlistedRuns}
                onChange={props.onShowUnlistedRunsChange}
              >
                <span class="flex-1">
                  {t('viewMenus.showHiddenRoutineRuns')}
                </span>
              </Dropdown.CheckboxItem>
            </Dropdown.Group>
            <ListFilterClearItem onSelect={clearAll} />
          </>
        }
      />
    </div>
  );
}

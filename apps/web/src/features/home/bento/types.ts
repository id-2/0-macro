export type HomeWidgetId =
  | 'mac-status'
  | 'ask-rox'
  | 'recent-sessions'
  | 'shortcuts'
  | 'video-lessons'
  | 'drive-pinned'
  | 'drive-recent'
  | 'team-chats'
  | 'my-tasks'
  | 'agents-mail'
  | 'pinned-bases'
  | 'crm-pipeline'
  | 'today-calendar'
  | 'feed'
  | 'mail-assistant'
  | 'session-review'
  | 'team-online';

export type HomeWidgetSpan = '1/3' | '1/2' | '2/3' | 'full';

export type HomeDockPanel = 'none' | 'activity';

export type HomeWidgetConfig = {
  id: HomeWidgetId;
  enabled: boolean;
  order: number;
  span: HomeWidgetSpan;
};

export type HomeLayoutPrefs = {
  version: 1;
  widgets: HomeWidgetConfig[];
  activeDockPanel: HomeDockPanel;
  showActivityToggle: boolean;
  /** `widgets` is a copy of what the server has, not a choice kept only here. */
  synced: boolean;
};

/** A row of a list widget. */
export type HomeListItem = {
  id: string;
  label: string;
  detail?: string;
  badge?: string;
  onClick?: () => void;
};

/**
 * What a list widget knows about its list. `ready` with no items is an
 * answer: there is nothing. The other two states never say that.
 */
export type HomeListStatus = 'loading' | 'error' | 'ready';

export type HomeListState = {
  status: HomeListStatus;
  items: readonly HomeListItem[];
  /** The rows are the last saved ones: refreshing them failed. */
  stale?: boolean;
  /** When the server last answered, once it has since Home opened. */
  checkedAt?: Date;
  retry?: () => void;
};

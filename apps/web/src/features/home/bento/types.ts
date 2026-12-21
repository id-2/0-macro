export type HomeWidgetId =
  | 'mac-status'
  | 'ask-rox'
  | 'recent-sessions'
  | 'shortcuts'
  | 'video-lessons'
  | 'team-announcements'
  | 'drive-pinned'
  | 'team-chats'
  | 'my-tasks'
  | 'agents-mail'
  | 'pinned-bases'
  | 'pr-reviews'
  | 'crm-pipeline'
  | 'passwords-quick'
  | 'today-calendar';

export type HomeWidgetSpan = '1/3' | '1/2' | '2/3' | 'full';

export type HomeDockPanel = 'none' | 'news' | 'activity';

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
  showNewsToggle: boolean;
  showActivityToggle: boolean;
};

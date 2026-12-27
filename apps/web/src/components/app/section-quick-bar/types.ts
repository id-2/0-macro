/** The sections that show the bar. */
export type SectionQuickId =
  | 'tasks'
  | 'mail'
  | 'agents'
  | 'crm'
  | 'reviews'
  | 'passwords';

export type QuickActionTone =
  | 'accent'
  | 'success'
  | 'warning'
  | 'failure'
  | 'neutral';

/** What a tile does. Every key has a handler, so no tile does nothing. */
export type QuickActionKey =
  | 'new-task'
  | 'compose'
  | 'filter-unread'
  | 'open-favorites'
  | 'new-agent'
  | 'open-prompts'
  | 'open-logs'
  | 'filter-today'
  | 'filter-overdue'
  | 'view-board'
  | 'open-pipeline'
  | 'filter-pending'
  | 'filter-mine'
  | 'new-secret'
  | 'filter-shared';

/** Actions only the section itself can carry out. */
export type QuickActionHandlers = Partial<Record<QuickActionKey, () => void>>;

export type QuickActionTile = {
  id: string;
  title: string;
  description: string;
  icon: string;
  tone: QuickActionTone;
  /** Optional default enabled state when the user has not customized this section yet. */
  defaultEnabled?: boolean;
  actionKey: QuickActionKey;
};

export type SectionQuickPrefs = {
  enabled: boolean;
  tileIds: string[];
};

export type SectionQuickStore = {
  version: 1;
  sections: Partial<Record<SectionQuickId, SectionQuickPrefs>>;
};

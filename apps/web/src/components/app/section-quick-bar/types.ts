export type SectionQuickId =
  | 'home'
  | 'activity'
  | 'chat'
  | 'inbox'
  | 'calendar'
  | 'tasks'
  | 'mail'
  | 'drive'
  | 'bases'
  | 'agents'
  | 'calls'
  | 'crm'
  | 'contacts'
  | 'reviews'
  | 'passwords'
  | 'extensions';

export type QuickActionTone =
  | 'accent'
  | 'success'
  | 'warning'
  | 'failure'
  | 'neutral';

export type QuickActionTile = {
  id: string;
  title: string;
  description: string;
  icon: string;
  tone: QuickActionTone;
  /** Optional default enabled state when the user has not customized this section yet. */
  defaultEnabled?: boolean;
  /** Optional navigation path or action key handled by the host section. */
  actionKey?: string;
};

export type SectionQuickPrefs = {
  enabled: boolean;
  tileIds: string[];
};

export type SectionQuickStore = {
  version: 1;
  sections: Partial<Record<SectionQuickId, SectionQuickPrefs>>;
};

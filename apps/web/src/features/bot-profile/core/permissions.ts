/** The types of action whose mode the owner chooses. */
export type ActionType =
  | 'read'
  | 'edit_workspace'
  | 'send_email'
  | 'send_message'
  | 'change_calendar'
  | 'share_access'
  | 'manage_people'
  | 'start_work'
  | 'use_connected_app'
  | 'act_on_website'
  | 'change_settings';

/** How far the bot goes on its own, from most to least. */
export const ACTION_MODES = [
  'do_it',
  'do_if_asked',
  'ask_first',
  'hand_over',
] as const;
export type ActionMode = (typeof ACTION_MODES)[number];

export type ModeSetting = { actionType: ActionType; mode: ActionMode };

/** What a bot leaves to its owner whatever the modes say. */
export const HARD_ACTIONS = ['password', 'payment', 'deletion'] as const;
export type HardAction = (typeof HARD_ACTIONS)[number];

/** A standing permission to act without asking. */
export type Grant = {
  id: string;
  actionType: ActionType;
  /** Who may be reached besides the owner, as the owner knows them. */
  recipients: string[];
  /** The websites it lets the bot open. */
  sites?: string[];
  /** The automation it is for; absent when it is the bot's own. */
  automation?: { name?: string };
  grantedAt: string;
};

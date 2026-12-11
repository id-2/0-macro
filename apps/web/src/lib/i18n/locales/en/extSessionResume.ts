// Namespace `extSessionResume`: package `rox.agent.session-resume`.
export default {
  card_name: 'Session resume',
  card_summary: 'Continues a turn that a restart interrupted.',
  card_description:
    'When a restart interrupts an agent mid-turn, Rox continues that turn once automatically. If the same turn fails a second time, Rox asks for explicit manual confirmation so an infinite loop cannot occur.',
  help_overview:
    'Auto-resume runs at most once per interruption chain. After a second failure you choose which sessions to continue or dismiss.',
  listing_task: 'Recover interrupted turns after restart',
  listing_example:
    'Auto-resume an interrupted turn once and ask for confirmation after a second failure.',
  listing_cap_auto_once: 'Automatic idempotent recovery once after a restart',
  listing_cap_no_loop:
    'Second failure requires explicit manual confirmation (no infinite loop)',
  listing_cap_recovery_card:
    'Recovery card to continue selected sessions or dismiss them',
  listing_first_run: 'Continue interrupted sessions',
  kw_resume: 'resume',
  kw_recovery: 'recovery',
  kw_restart: 'restart',
  tool_resume_status_title: 'Session resume status',
  panel_recovery: 'Interrupted sessions',
  panel_settings: 'Session resume',
  command_continue_interrupted: 'Continue interrupted sessions',
  perm_sessions_read_reason:
    'Find sessions whose latest turn was interrupted by a restart.',
  perm_sessions_write_reason:
    'Send one continuation prompt to resume an interrupted session.',
  setting_policy_label: 'After a restart',
  setting_policy_help:
    'What to do when a session turn is interrupted for the first time.',
  setting_policy_resume: 'Continue automatically once',
  setting_policy_ask: 'Ask me before continuing',
  setting_policy_off: 'Do nothing',
  'setting_repeat-policy_label': 'After a second failure',
  'setting_repeat-policy_help':
    'What to do if a resumed turn is interrupted again.',
  'setting_repeat-policy_ask': 'Require explicit confirmation',
  'setting_repeat-policy_off': 'Stop and clear marker',
  setting_concurrency_label: 'Concurrent restorations',
  setting_concurrency_help:
    'Maximum number of interrupted sessions resumed at the same time (1-4).',
  'setting_selection-limit_label': 'Individual selection limit',
  'setting_selection-limit_help':
    'Maximum sessions listed individually in the recovery card (1-50).',
  ui_card_title: 'Continue interrupted sessions?',
  ui_card_continue: 'Continue selected',
  ui_card_dismiss: 'Do not continue',
  ui_no_interrupted: 'No interrupted sessions waiting for recovery.',
  ui_resume_confirmed: 'Selected sessions queued to continue.',
  ui_resume_dismissed: 'Interrupted sessions dismissed.',
  'ui_status_awaiting-decision': 'Awaiting confirmation',
  ui_status_queued: 'Queued',
  ui_status_resuming: 'Continuing',
  ui_status_resumed: 'Continued',
  ui_status_failed: 'Could not continue',
  aria_recovery_card: 'Session recovery decision card',
  aria_recovery_panel: 'Interrupted sessions side panel',
  aria_settings_page: 'Session resume settings',
  aria_select_session: 'Select session {{title}} to continue',
  aria_continue_selected: 'Continue selected interrupted sessions',
  aria_dismiss_all: 'Do not continue interrupted sessions',
  diag_sessions_read_missing: 'Permission sessions.read is revoked.',
  diag_sessions_write_missing:
    'Permission sessions.write is revoked; sessions cannot be resumed.',
  diag_concurrency_invalid:
    'Concurrent restorations must be an integer between 1 and 4.',
  error_busy: 'The session is already running.',
  error_failed: 'Could not continue: {{reason}}',
};

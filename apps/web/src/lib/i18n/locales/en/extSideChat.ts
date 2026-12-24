// Namespace `extSideChat`: package `rox.side-chat` (D03).
export default {
  card_name: 'Side conversation',
  card_summary:
    'Branch the conversation at the current message and continue beside it.',
  card_description:
    'The /side command copies the conversation up to the current message into a side conversation beside the main dialog. Reply in the side branch and return at any time without modifying the main dialog.',
  help_overview:
    'Run /side or pick "Branch here" on a message. The side conversation keeps a link to the source message; disabling the extension closes the side pane while leaving created conversations intact.',
  listing_first_run: 'Start a side conversation (/side)',
  command_side: 'Side conversation (/side)',
  keyword_side: 'side',
  keyword_branch: 'branch',
  action_branch_here: 'Branch here into side conversation',
  panel_side_pane: 'Side conversation',
  panel_side_list: 'Side conversations',
  panel_settings: 'Side conversation',
  tool_side_branch_title: 'Branch into side conversation',
  perm_sessions_read_reason:
    'Read the source conversation history up to the branch message.',
  perm_sessions_start_reason: 'Create a new side conversation owned by you.',
  perm_sessions_write_reason:
    'Send replies in the side conversation without changing the main dialog.',
  'setting_list-visible-rows_label': 'Visible rows in side list',
  'setting_list-visible-rows_help':
    'How many side conversations are shown before scrolling, from 1 to 25.',
  'setting_auto-focus-side_label': 'Focus the side pane after /side',
  'setting_auto-focus-side_help':
    'Move cursor focus into the side conversation composer automatically.',
  'setting_max-links-per-source_label':
    'Maximum side branches per conversation',
  'setting_max-links-per-source_help':
    'Limit on stored side links per source conversation, from 1 to 100.',
  ui_backlink: 'Branched from {{sourceId}} at message {{messageId}}',
  ui_return_main: 'Return to main dialog',
  ui_reply_placeholder: 'Reply in side conversation…',
  ui_reply_aria: 'Reply message in side conversation',
  ui_send_reply: 'Send',
  ui_empty_list: 'No side conversations branched from this dialog yet.',
  ui_open_side: 'Open',
  ui_no_active_side:
    'Run /side on a conversation message to open a side branch.',
  ui_diag_ok: 'Side conversation is healthy.',
  ui_source_transcript: 'Main transcript',
  ui_side_transcript: 'Side branch transcript',
  ui_transcript_empty: 'No transcript entries loaded yet.',
  ui_start_branch: 'Branch conversation',
  ui_copied_turns: '{{count}} turns copied',
  ui_read_only_notice: 'Read-only: sessions.write is needed to send replies.',
  ui_save_settings: 'Save',
  error_transcript_failed: 'Could not load conversation transcript.',
  error_reply_failed: 'Could not send reply to side conversation.',
  error_settings_save_failed: 'Could not save side conversation settings.',
  error_no_turn: 'This conversation has no messages to branch from.',
  error_side_source:
    'A side conversation cannot start another side conversation.',
  error_subagent_source:
    'A subagent conversation cannot start a side conversation.',
  error_create_failed: 'Could not create the side conversation. Try again.',
  error_permission_denied:
    'Required session permissions are missing for side conversations.',
  error_invalid_settings:
    'Side conversation settings are out of allowed bounds.',
};

// Namespace `extConversationGroups`: package `rox.conversation-groups`.
export default {
  card_name: 'Conversation Groups',
  card_summary:
    'Sort and group conversations into collapsible sections with permitted bulk actions.',
  card_description:
    'Organizes conversations with manual ordering, sort modes, and collapsible sections. Runs bulk actions across selected conversations while checking permissions per item and reporting partial results. Order persists across restarts per profile.',
  help_overview:
    'Switch sort order to Manual to drag conversations into custom order, or select multiple conversations for bulk actions.',
  listing_first_run: 'Open Conversation Groups',
  panel_groups: 'Conversation Groups',
  panel_settings: 'Conversation Groups',
  action_bulk: 'Bulk conversation action',
  command_collapse_all: 'Collapse all conversation sections',
  perm_sessions_read_reason:
    'List conversations you can open in order to sort and group them.',
  perm_sessions_write_reason:
    'Archive, restore, or mark selected conversations where you have permission.',
  perm_profile_read_reason:
    'Scope saved order, custom groups, and collapsed sections to the active profile.',
  'setting_sort-mode_label': 'Sort order',
  'setting_sort-mode_manual': 'Manual',
  'setting_sort-mode_recent': 'Most recent',
  'setting_sort-mode_waiting': 'Waiting longest',
  'setting_sort-mode_created': 'Created date',
  'setting_group-by_label': 'Group by',
  'setting_group-by_none': 'None',
  'setting_group-by_status': 'Status',
  'setting_group-by_type': 'Type',
  'setting_group-by_custom': 'Custom groups',
  'setting_confirm-bulk_label': 'Ask before running bulk actions',
  ui_result_partial:
    '{{done}} done, {{refused}} refused, {{unchanged}} unchanged',
  ui_ungrouped: 'Ungrouped',
  ui_empty: 'No conversations in this section',
  sidebar_group_title: 'Conversation Groups',
  action_open_bulk_reply: 'Bulk reply',
  ui_loading_conversations: 'Loading conversations...',
  ui_create_group: 'Create group',
  ui_new_group_placeholder: 'New group name',
  ui_rename_group: 'Rename',
  ui_delete_group: 'Delete group',
  ui_delete_group_confirm:
    'Delete group "{{title}}"? Conversations stay available in Ungrouped.',
  ui_save: 'Save',
  ui_cancel: 'Cancel',
  ui_move_to_group: 'Move to group',
  ui_move_up: 'Up',
  ui_move_down: 'Down',
  ui_collapse_section: 'Collapse',
  ui_expand_section: 'Expand',
  ui_selected_count: '{{count}} selected',
  ui_select_all: 'Select all',
  ui_clear_selection: 'Clear',
  ui_bulk_reply_label: 'Reply to selected conversations',
  ui_bulk_reply_placeholder: 'Write a message to send to selected threads...',
  ui_bulk_reply_send: 'Send bulk reply',
  ui_bulk_reply_confirm_title: 'Send reply to {{count}} conversations?',
  ui_bulk_reply_confirm_body:
    'This message will be submitted to each selected conversation: "{{preview}}"',
  ui_bulk_reply_summary:
    '{{sent}} sent, {{refused}} refused, {{failed}} failed',
  ui_bulk_reply_status_sent: 'Sent',
  ui_bulk_reply_status_refused: 'Refused',
  ui_bulk_reply_status_failed: 'Failed',
  error_load_conversations: 'Could not load conversations.',
  error_group_name_empty: 'Enter a group name first.',
  error_reply_empty: 'Enter a reply message first.',
  error_settings_save_failed: 'Could not save conversation groups setting.',
  error_no_permission: 'You cannot modify this conversation.',
  error_order_not_saved: 'Could not save conversation order.',
  diag_missing_sessions_read:
    'Conversation Groups needs sessions.read to list conversations.',
  diag_missing_sessions_write:
    'Bulk actions are unavailable because sessions.write is revoked.',
};

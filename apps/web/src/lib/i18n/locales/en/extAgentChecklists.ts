// English messages for `rox.agent-checklists` (namespace `extAgentChecklists`).
export default {
  card_name: 'Agent checklists',
  card_summary:
    'Persistent checklists with completion tracking on sessions and tasks.',
  card_description:
    'Attach persistent checklists to agent sessions and tasks. Add, toggle, and remove items in the side panel and see live completion counters in message footers.',
  help_overview:
    'Items are persisted per session or task id and summarize automatically in the chat message footer.',
  panel_checklists_title: 'Checklists',
  slot_footer_title: 'Checklist progress',
  tool_update_title: 'Update checklist',
  perm_messages_read_reason:
    'Display live checklist completion counts in the chat message footer.',
  badge_completion: '{{done}}/{{total}} done',
  action_add: 'Add item',
  action_remove: 'Remove',
  placeholder_new_item: 'Add a checklist item',
  aria_new_item: 'New checklist item label',
  empty_title: 'No checklist items',
  empty_body: 'Add items above to track progress for this scope.',
  error_empty_label: 'Enter an item label before adding.',
  error_permission_denied:
    'Permission messages.read is required for the footer slot.',
} as const;

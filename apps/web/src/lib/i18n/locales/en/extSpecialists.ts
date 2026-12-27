// Namespace `extSpecialists`: clean-room package `rox.specialists`.
export default {
  card_name: 'Specialists',
  card_summary:
    'Independent catalog of specialist assistants with isolated conversations, project roles, and personal memory.',
  card_description:
    'Create dedicated specialists for recurring domains of work. Each specialist keeps isolated instructions, private memory, linked projects, and its own conversation list. Disabling the extension restores the standard Agents navigation while preserving all conversations and stored data.',
  help_overview:
    'Disabling Specialists restores standard navigation without losing conversations or specialist memories. Deleting extension data clears stored specialist records separately.',
  listing_first_run: 'Open Specialists',
  panel_specialists: 'Specialists',
  panel_settings: 'Specialists',
  action_assign_specialist: 'Assign to specialist',
  command_new_specialist: 'Create specialist',
  tool_read_state_title: 'Read specialist state',
  tool_update_state_title: 'Update specialist state',
  perm_sessions_read_reason:
    'List and scope agent conversations per specialist.',
  perm_sessions_write_reason:
    'Bind and archive conversations belonging to a specialist.',
  perm_sessions_start_reason:
    'Start new conversations with the selected specialist instructions.',
  perm_profile_read_reason:
    'Keep specialist catalogs and memories scoped to the active profile.',
  'setting_auto-complete-days_label':
    'Mark idle specialist conversations completed after (days)',
  'setting_auto-archive-enabled_label':
    'Archive completed conversations automatically',
  'setting_auto-archive-days_label':
    'Archive completed conversations after (days)',
  ui_empty: 'No specialists created in this profile yet',
  ui_empty_filtered: 'No specialists match this search.',
  ui_search_placeholder: 'Filter specialists by name or role...',
  ui_new_specialist: 'New specialist',
  ui_create_title: 'Create specialist',
  ui_edit_title: 'Edit specialist',
  ui_assign_here: 'Assign to session',
  ui_active_badge: 'Active',
  ui_save: 'Save',
  ui_cancel: 'Cancel',
  ui_delete: 'Delete',
  ui_delete_confirm_title: 'Delete specialist?',
  ui_delete_confirm_body:
    'Delete "{{name}}" along with its project links and session bindings.',
  ui_tab_prompt: 'Prompt',
  ui_tab_memory: 'Memory',
  ui_tab_settings: 'Settings',
  ui_tab_links: 'Links',
  ui_field_name: 'Name',
  ui_field_role: 'Role',
  ui_field_instructions: 'System prompt',
  ui_field_memory: 'Personal memory',
  ui_field_settings_json: 'Settings JSON',
  ui_field_project_id: 'Project id',
  ui_field_project_role: 'Project role',
  ui_role_owner: 'Owner',
  ui_role_member: 'Member',
  ui_link_project: 'Link project',
  ui_hash_label: 'Hash: {{hash}}',
  ui_revision_label: 'v{{revision}}',
  ui_chars_count: '{{used}} / {{max}} chars',
  ui_projects: 'Linked projects',
  ui_conversations: 'Conversations',
  ui_toast_created: 'Specialist created.',
  ui_toast_updated: 'Specialist saved.',
  ui_toast_deleted: 'Specialist deleted.',
  ui_toast_assigned: 'Session assigned to specialist.',
  ui_toast_linked: 'Project linked.',
  instructions_specialist_title: 'Specialist scoping guidance',
  slot_header_badge_title: 'Active specialist badge',
  error_invalid_input: 'Name and role are required.',
  error_project_already_owned: 'This project already has an owner specialist.',
  error_state_conflict:
    'The specialist state changed concurrently. Reload and retry.',
  error_memory_full: 'Specialist memory is limited to 3,000 characters.',
  error_settings_invalid_json:
    'Specialist settings must be a valid JSON object.',
  error_session_unbound: 'This conversation is not bound to any specialist.',
  diag_missing_sessions_read:
    'Specialists requires sessions.read to isolate per-specialist conversations.',
};

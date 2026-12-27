// Namespace `extAgentAnnotations`: package `rox.agent-annotations`.
export default {
  card_name: 'Element Annotations',
  card_summary:
    'Pin validated browser element annotations with comments, severity, and tags.',
  card_description:
    'Attach structured annotation pins to browser elements using validated CSS selectors, severity levels, tag filters, comment editing, and open/resolved status toggles.',
  help_overview:
    'Use the browser toolbar pin button or open the Element Annotations side panel on an agent session to create, filter, and resolve element pins.',
  listing_first_run: 'Open element annotations',
  slot_toolbar_title: 'Element annotation pins',
  panel_title: 'Element Annotations',
  tool_create_title: 'Create element annotation',
  tool_update_comment_title: 'Update annotation comment',
  perm_sessions_read_reason:
    'Show and manage element annotation pins bound to an agent session.',
  setting_default_severity_label: 'Default severity',
  setting_default_severity_help:
    'Severity assigned to newly created element annotation pins.',
  severity_all: 'All severities',
  severity_info: 'Info',
  severity_warning: 'Warning',
  severity_critical: 'Critical',
  status_all: 'All',
  status_open: 'Open',
  status_resolved: 'Resolved',
  ui_toolbar_pins: 'Pins: {{count}}',
  ui_toolbar_add: 'Pin',
  ui_empty_title: 'No element annotations',
  ui_empty_description:
    'Create a pin with a target URL, CSS selector, and comment to track page feedback.',
  ui_form_heading: 'New element pin',
  ui_field_url: 'Page URL',
  ui_field_selector: 'CSS selector',
  ui_field_comment: 'Comment',
  ui_field_severity: 'Severity',
  ui_field_tags: 'Tags (comma-separated)',
  ui_filter_severity_label: 'Filter by severity',
  ui_filter_tag_label: 'Filter by tag',
  ui_tag_all: 'All tags',
  ui_action_create: 'Create pin',
  ui_action_edit: 'Edit comment',
  ui_action_save: 'Save comment',
  ui_action_cancel: 'Cancel',
  ui_toggle_resolved: 'Resolved',
  ui_notice_created: 'Annotation pin created.',
  ui_notice_updated: 'Annotation comment updated.',
  ui_notice_toolbar_pin: 'Opened pin flow for {{url}}.',
  ui_error_invalid_url:
    'Only https:// or loopback http:// page URLs are allowed.',
  ui_error_invalid_selector:
    'Enter a valid CSS selector without scripts or unmatched brackets.',
  ui_error_empty_comment: 'Enter a comment before saving.',
  diag_missing_sessions_read: 'Session read permission is revoked.',
};

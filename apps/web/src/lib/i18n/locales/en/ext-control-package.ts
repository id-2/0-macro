export default {
  card_name: 'Control acceptance package',
  card_summary:
    'Test-only package with a command, side panel and event handler to verify host extensibility.',
  card_description:
    'Connects through the standard Rox Extension SDK without any host-side special case. Excluded from the 50 curated catalog adaptations.',
  listing_task:
    'Verify command, panel and event registration, permission checks and clean teardown.',
  listing_example:
    'Run the control ping command, inspect the side panel, deliver an event twice and disable the package.',
  listing_first_run: 'Run control ping',
  cap_command: 'Registers one command palette action',
  cap_panel: 'Renders one side panel on documents and tasks',
  cap_event: 'Handles object.opened and notification.received idempotently',
  command_ping: 'Control: run ping check',
  command_ping_keyword: 'control ping acceptance',
  panel_title: 'Control package status',
  panel_no_target: 'No active object',
  panel_target_label: 'Target',
  panel_ping_count_label: 'Completed pings',
  panel_last_marker_label: 'Last marker',
  panel_event_count_label: 'Unique events',
  panel_none: 'None',
  perm_tasks_read_reason:
    'Reads a bounded task list during the control ping command to prove host permission enforcement.',
  setting_marker_prefix_label: 'Marker prefix',
  setting_marker_prefix_help:
    'Prefix written to the ping marker in extension storage.',
  toast_ping_done: 'Control ping {{marker}} ({{count}} tasks)',
  diag_not_active: 'Control package is not active.',
  diag_permission_missing: 'Required tasks.read capability is not granted.',
} as const;

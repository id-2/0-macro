export default {
  card_name: 'Reveal in Finder',
  card_summary:
    'Safely validate local paths and reveal projects or files in Finder when available.',
  card_description:
    'Add Reveal in Finder actions to projects, files, and pane headers. Strictly normalizes paths and rejects traversal segments, NUL bytes, and non-local URI schemes. Shows an honest fallback notice with optional path copy when no native desktop Finder bridge is present.',
  help_overview:
    'Use the object menu, pane header button, or command palette to reveal a validated local path. In web or remote sessions without a native Finder bridge, the extension offers path copy instead.',
  listing_first_run: 'Reveal in Finder',
  action_reveal_in_finder: 'Reveal in Finder',
  slot_finder_pane_action: 'Reveal in Finder',
  command_reveal: 'Reveal in Finder',
  panel_settings: 'Reveal in Finder',
  perm_projects_read_reason:
    'Read the selected project metadata to resolve its directory path.',
  perm_attachments_read_reason:
    'Read the selected file metadata to resolve its local path.',
  perm_files_read_reason:
    'Validate local filesystem paths inside an explicitly granted directory when available.',
  'setting_copy-path-fallback_label': 'Copy path when Finder is unavailable',
  'setting_copy-path-fallback_help':
    'Copy the normalized path to the clipboard when running in a browser or remote session.',
  'setting_prefer-parent-dir_label': 'Prefer parent directory for files',
  ui_bridge_unavailable: 'Native Finder unavailable',
  ui_bridge_unavailable_detail:
    'Native Finder reveal is unavailable in browser or remote sessions. Paths are still validated and can be copied safely.',
  ui_bridge_available: 'Native Finder available',
  ui_reveal_button: 'Finder',
  ui_validate_path_heading: 'Safe path checker',
  ui_path_placeholder: '/Users/name/Projects/app',
  ui_check_path: 'Validate and reveal',
  ui_copy_path: 'Copy normalized path',
  ui_normalized_label: 'Normalized path',
  ui_recent_heading: 'Recent attempts',
  ui_recent_empty: 'No reveal attempts recorded.',
  ui_copied_toast: 'Normalized path copied.',
  ui_bridge_fallback_toast:
    'Native Finder bridge is unavailable in this session.',
  ui_reveal_dispatched_toast: 'Reveal request dispatched.',
  error_empty_path: 'Enter a non-empty local path.',
  error_path_traversal: 'Path traversal segments (..) are rejected for safety.',
  error_control_char:
    'Path contains a NUL byte or control character and was rejected.',
  error_non_local_scheme:
    'Only local filesystem paths are allowed. URI schemes are rejected.',
  error_path_too_long: 'Path exceeds the maximum allowed length of 1024 bytes.',
} as const;

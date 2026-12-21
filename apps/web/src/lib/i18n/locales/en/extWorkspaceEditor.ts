export default {
  card_name: 'Workspace editor',
  card_summary:
    'File tree, search, tabs and safe saving for the working copy of a session.',
  card_description:
    'Open the working copy behind an agent session. Browse the file tree, search text across files, keep files in tabs and edit them. A save checks the file revision and stops when someone else changed the file.',
  help_revision: 'Each save compares the file with the version you opened.',
  listing_first_run: 'Search in workspace files',
  panel_workspace_files: 'Workspace files',
  panel_workspace_browser: 'Workspace browser',
  panel_settings: 'Workspace editor settings',
  command_search_in_files: 'Search in workspace files',
  command_go_to_file: 'Go to workspace file',
  action_open_in_editor: 'Open in editor',
  action_save: 'Save',
  tool_workspace_files_title: 'Workspace files',
  adapter_workspace_files: 'Workspace files executor adapter',
  perm_sessions_read_reason:
    'Identify the active session and its working copy.',
  perm_files_read_reason:
    'Show the file tree of the session workspace, open files and search their text.',
  perm_files_write_reason:
    'Save a file in the session workspace when its revision still matches.',
  'setting_excluded-directories_label': 'Excluded directories',
  'setting_show-hidden_label': 'Show dotfiles',
  label_editor_buffer: 'File content',
  state_no_open_file: 'Select a file from the workspace tree to open it.',
  conflict_title: 'The file changed on disk',
  conflict_body: 'Someone changed this file after you opened it.',
  conflict_reload: 'Reload',
  conflict_overwrite: 'Overwrite',
  error_path_escape: 'This path is outside the workspace.',
  error_too_large: 'Files over 4 MB open read-only.',
  error_search_truncated: 'Search stopped at 2,000 hits.',
  error_regex_timeout: 'This pattern took too long and was stopped.',
} as const;

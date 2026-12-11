export default {
  card_name: 'Machine files',
  card_summary:
    'Browse, upload and rename files in a directory you grant on a machine.',
  card_description:
    'Work with files on a Rox computer or a paired machine inside one directory you grant. Upload files in resumable chunks, rename them, open them and pass a file to the agent of a session.',
  help_grant:
    'Choose one directory. The extension cannot read or change anything outside it.',
  listing_first_run: 'Open Machine files',
  panel_machine_files: 'Machine files',
  panel_session_files: 'Session files',
  panel_settings: 'Machine files settings',
  action_open: 'Open file',
  action_rename: 'Rename',
  action_send_to_agent: 'Send to agent',
  action_upload: 'Upload',
  command_open: 'Open Machine files',
  adapter_files: 'Machine files executor adapter',
  perm_sessions_read_reason: 'Check which session receives a file attachment.',
  perm_sessions_write_reason:
    'Attach a file you select to a prompt of a session you can edit.',
  perm_files_read_reason:
    'List the granted directory and open the files you select.',
  perm_files_write_reason:
    'Upload files, rename entries and create folders in the granted directory.',
  'setting_show-hidden_label': 'Show hidden files',
  'setting_chunk-size-bytes_label': 'Upload chunk size',
  'setting_start-in-session-workspace_label':
    'Open the session tab in the session workspace',
  state_empty_directory: 'This directory is empty.',
  toast_renamed: 'File renamed.',
  toast_attached_to_agent: 'File attached to the agent session.',
  error_path_escape: 'This path is outside the granted directory.',
  error_grant_revoked: 'Access to this directory was revoked.',
  error_name_exists: 'An entry with this name already exists.',
  error_invalid_name: 'This name is not allowed.',
  error_machine_offline: 'The machine is offline.',
  error_permission_denied: 'Permission required to perform this action.',
} as const;

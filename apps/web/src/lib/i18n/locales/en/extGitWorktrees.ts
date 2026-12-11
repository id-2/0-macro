export default {
  card_name: 'Git worktrees',
  card_summary: 'Create and switch Git worktrees from a session.',
  card_description:
    'Ask for work on a new branch. The agent creates a separate Git worktree, continues there and can return to the source checkout. Your current checkout stays as it is.',
  help_overview:
    'Disabling the extension removes the tools. Existing worktrees and branches stay.',
  panel_settings: 'Git worktrees settings',
  adapter_worktree: 'Shared Git worktree executor adapter',
  tool_enter_title: 'Enter Git worktree',
  tool_exit_title: 'Exit Git worktree',
  card_worktree_result: 'Git worktree status',
  badge_worktree_created: 'Worktree created',
  badge_worktree_entered: 'Worktree entered',
  label_path: 'Path',
  label_branch: 'Branch',
  label_base_commit: 'Base commit',
  perm_sessions_read_reason:
    'Read the session repository root and worktree status.',
  perm_sessions_write_reason: 'Move this session into the worktree and back.',
  perm_process_launch_reason:
    'Runs Git on your machine to create and list worktrees.',
  perm_files_write_reason:
    'Writes the new checkout under .agents/worktrees in the repository.',
  setting_directory_label: 'Worktree folder inside the repository',
  'setting_name-prefix_label': 'Prefix for generated names',
  'setting_retain-on-archive_label':
    'Keep worktrees when a session is archived',
  'setting_timeout-ms_label': 'Git command timeout (ms)',
  'setting_max-output-bytes_label': 'Maximum Git output (bytes)',
  error_already_exists:
    'A branch or folder with this name already exists. Choose another name or enter the existing worktree.',
  error_not_found: 'No worktree with this name exists in this repository.',
  error_not_entered: 'This session is not inside a worktree.',
  error_invalid_argument: 'The worktree name or start revision is not valid.',
  error_command_failed:
    'Git reported an error. The branch and folder created so far are kept.',
  error_timeout:
    'Git did not finish in time. Check the repository before retrying.',
  error_executor_unavailable:
    'This session has no connected machine. Pair a machine in Settings to use worktrees.',
} as const;

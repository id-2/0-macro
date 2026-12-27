export default {
  card_name: 'Git worktrees',
  card_summary: 'Create and switch Git worktrees from a session.',
  card_description:
    'Ask for work on a new branch. The agent creates a separate Git worktree, continues there and can return to the source checkout. Your current checkout stays as it is.',
  help_overview:
    'Disabling the extension removes the tools. Existing worktrees and branches stay.',
  panel_settings: 'Git worktrees settings',
  panel_worktree_pool: 'Worktree pool',
  action_create_worktree: 'New worktree',
  action_switch_worktree: 'Switch',
  action_prune_worktree: 'Prune',
  action_cancel: 'Cancel',
  action_confirm_prune: 'Prune worktree',
  action_save_settings: 'Save settings',
  action_refresh: 'Refresh',
  dialog_create_title: 'Create Git worktree',
  dialog_create_description:
    'Create an isolated branch and checkout under the configured worktree folder.',
  dialog_prune_title: 'Prune Git worktree?',
  dialog_prune_description:
    'Removes the worktree registration for {{name}}. Uncommitted work blocks removal.',
  label_worktree_name: 'Worktree name',
  label_base_ref: 'Base ref',
  placeholder_worktree_name: 'fix-login-retry',
  placeholder_base_ref: 'HEAD',
  badge_status_warm: 'Warm',
  badge_status_active: 'Active',
  badge_status_dirty: 'Dirty',
  badge_status_prunable: 'Prunable',
  badge_head: 'HEAD',
  state_no_worktrees: 'No worktrees in the pool yet.',
  state_no_worktrees_description:
    'Create a warm worktree to isolate branch changes from your main checkout.',
  state_missing_permissions: 'Missing optional grants',
  toast_worktree_created: 'Worktree {{name}} added to pool.',
  toast_worktree_switched: 'Switched session to {{name}}.',
  toast_worktree_pruned: 'Worktree {{name}} pruned.',
  toast_settings_saved: 'Git worktree settings saved.',
  error_dirty_worktree:
    'This worktree has uncommitted changes. Clean it before pruning.',
  error_invalid_slug:
    'Use lowercase letters, digits, and hyphens (1 to 63 chars, starting with letter or digit).',
  error_invalid_base_ref:
    'Enter a valid branch, tag, or commit without leading dashes or range syntax.',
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

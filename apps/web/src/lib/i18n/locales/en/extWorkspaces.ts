export default {
  card_name: 'Workspaces',
  card_summary:
    'Switch between multi-repo workspaces with branch, dirty, ahead/behind badges, and safe sync previews.',
  card_description:
    'Groups local repositories into switchable workspaces, highlights dirty and diverged checkouts, and generates fast-forward-only sync previews before updating any repository.',
  help_overview:
    'Filter by workspace group or name. Safe sync never force-pushes or overwrites uncommitted changes.',
  panel_workspaces: 'Workspaces',
  command_open: 'Open workspaces switcher',
  keyword_workspace: 'workspace',
  keyword_repo: 'repository',
  tool_list_title: 'List workspace repositories',
  tool_sync_title: 'Preview or run safe workspace sync',
  perm_projects_read_reason:
    'Read registered workspace projects and repository metadata.',
  perm_files_read_reason:
    'Inspect local repository cleanliness and branch HEAD status.',
  perm_process_launch_reason:
    'Run fast-forward Git fetches and pulls when applying a sync.',
  setting_default_group_label: 'Default workspace group',
  setting_skip_dirty_label: 'Skip dirty repositories during sync',
  action_refresh: 'Refresh',
  action_preview_sync: 'Preview sync',
  action_apply_sync: 'Apply safe sync',
  action_switch: 'Open',
  action_cancel: 'Cancel',
  label_group_all: 'All groups',
  label_search: 'Filter repositories',
  label_search_placeholder: 'Search by repo, branch, or path',
  label_group_select: 'Workspace group',
  label_dirty: 'Dirty',
  label_clean: 'Clean',
  label_ahead: '+{{count}} ahead',
  label_behind: '-{{count}} behind',
  label_detached: 'Detached HEAD',
  label_active: 'Active',
  label_empty_title: 'No workspace repositories yet.',
  label_empty_description:
    'Repositories appear here after workspace discovery completes.',
  dialog_sync_title: 'Safe sync preview',
  dialog_sync_description:
    'Only clean fast-forward repositories are updated. Dirty and diverged repositories are skipped.',
  sync_fast_forward: 'Fast-forward',
  sync_up_to_date: 'Up to date',
  sync_skipped_dirty: 'Skipped (dirty)',
  sync_skipped_diverged: 'Skipped (diverged)',
  sync_skipped_detached: 'Skipped (detached)',
  sync_blocked_permission: 'Blocked (missing process.launch)',
  toast_switched: 'Switched active workspace to {{name}}.',
  toast_sync_applied: 'Safe sync queued for {{count}} repository(ies).',
  error_sync_failed: 'Could not run workspace sync.',
} as const;

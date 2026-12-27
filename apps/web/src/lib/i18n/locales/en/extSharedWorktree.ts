export default {
  card_name: 'Shared Worktree',
  card_summary:
    'Share a worktree with redacted join codes, peer file attribution, conflict detection, and checkpoint rewinds.',
  card_description:
    'Tracks which peer changed each file range, detects overlapping conflicts before syncing, keeps raw join tokens out of audit records, and guards checkpoint rewinds with confirmation.',
  help_overview:
    'Only a redacted join-code fingerprint is recorded in state and audit history. Rewinding restores files to the selected checkpoint.',
  panel_shared_worktree: 'Shared worktree',
  tool_share_title: 'Manage shared worktree access',
  tool_sync_title: 'Sync shared worktree changes',
  tool_rewind_title: 'Rewind to checkpoint',
  perm_sessions_read_reason:
    'Associate shared worktree peers and checkpoints with the active session.',
  perm_projects_read_reason:
    'Display shared worktree status inside project side panels.',
  perm_sessions_share_reason:
    'Enable, rotate, or revoke shared worktree join codes.',
  perm_files_write_reason:
    'Restore worktree files when rewinding to a saved checkpoint.',
  setting_auto_checkpoint_label: 'Save a checkpoint before syncing',
  setting_max_checkpoints_label: 'Maximum checkpoints to retain',
  action_enable_share: 'Enable sharing',
  action_rotate_code: 'Rotate code',
  action_revoke_share: 'Revoke',
  action_sync: 'Sync now',
  action_rewind: 'Rewind',
  action_confirm_rewind: 'Rewind checkpoint',
  action_cancel: 'Cancel',
  label_share_state: 'Sharing status',
  label_share_active: 'Active',
  label_share_revoked: 'Revoked',
  label_fingerprint: 'Audit fingerprint: {{fingerprint}}',
  label_changes: 'Peer changes',
  label_conflicts: 'Conflicts detected ({{count}})',
  label_conflict_badge: 'Conflict',
  label_checkpoints: 'Checkpoints',
  label_lines_range: 'L{{start}}-L{{end}}',
  label_no_changes: 'No peer file changes recorded yet.',
  label_no_checkpoints: 'No checkpoints saved yet.',
  label_empty_description:
    'Enable sharing or run a sync to inspect peer attribution and checkpoints.',
  dialog_rewind_title: 'Rewind to checkpoint?',
  dialog_rewind_description:
    'Restores shared worktree state to checkpoint "{{label}}" ({{id}}). Later edits may be overwritten.',
  toast_share_updated: 'Shared worktree state updated.',
  toast_synced: 'Shared worktree synced with {{conflicts}} conflict(s).',
  toast_rewound: 'Rewound to checkpoint {{label}}.',
  error_action_failed: 'Could not update the shared worktree state.',
} as const;

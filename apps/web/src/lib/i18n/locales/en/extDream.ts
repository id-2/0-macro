// Namespace `extDream`: package `rox.dream`.
export default {
  card_name: 'Dream memory',
  card_summary: 'Memory consolidation dry-runs and backup restore.',
  card_description:
    'Review scheduled nightly memory consolidation diffs before applying changes. Discard noisy merges or restore a previous memory backup safely.',
  help_overview:
    'Inspect the dry-run consolidation diff, apply or discard the candidate merge, and confirm before restoring a previous backup.',
  panel_dream: 'Dream consolidation',
  tool_status_title: 'Dream status',
  tool_run_title: 'Run dream consolidation',
  perm_memory_read_reason:
    'Read project memory records to prepare consolidation dry-runs.',
  perm_memory_write_reason:
    'Apply approved memory consolidations or restore a backup.',
  status_pending_review: 'Dry-run ready',
  status_applied: 'Applied',
  status_discarded: 'Discarded',
  status_restored: 'Restored',
  action_apply: 'Apply merge',
  action_discard: 'Discard dry-run',
  action_restore: 'Restore backup',
  action_confirm_restore: 'Restore',
  action_cancel: 'Cancel',
  dialog_restore_title: 'Restore memory backup?',
  dialog_restore_body:
    'Replace current consolidated memory with backup {{backupId}}?',
  label_backups: 'Backups',
  label_dry_run_diff: 'Consolidation dry-run diff',
  empty_backups: 'No backups recorded yet.',
  aria_dream_panel: 'Dream consolidation panel',
  toast_applied: 'Consolidation applied and backup saved',
  toast_discarded: 'Dry-run discarded',
  toast_restored: 'Backup restored',
  diag_missing_memory_read: 'Permission memory.read is revoked.',
  diag_missing_memory_write: 'Permission memory.write is revoked.',
};

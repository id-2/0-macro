// English messages for `rox.session-handoff` (namespace `extSessionHandoff`).
export default {
  card_name: 'Session handoff',
  card_summary:
    'Pass a selected part of a session to another agent or machine, with a link to the original.',
  card_description:
    'Continue work in a new session on another provider or machine. Pick the turn range, review what is included and excluded, then confirm. Replaying creates no duplicates, and credentials or unauthorized files are always excluded.',
  help_overview:
    'Preview shows every excluded credential and inaccessible attachment before you confirm the transfer.',
  listing_first_run: 'Start session handoff',
  panel_handoff: 'Hand off',
  panel_settings: 'Session handoff',
  action_handoff_up_to_here: 'Hand off up to here',
  command_start_handoff: 'Hand off session range',
  keyword_handoff: 'handoff',
  keyword_transfer: 'transfer',
  tool_preview_title: 'Preview session handoff',
  tool_start_title: 'Start confirmed session handoff',
  perm_sessions_read_reason:
    'Read the selected turn range of the source session to build the handoff document.',
  perm_sessions_start_reason:
    'Open the receiving session on the chosen agent or machine.',
  perm_files_read_reason:
    'Attach files from the selected range that you are authorized to open.',
  'setting_default-target-agent_label': 'Default target agent',
  'setting_include-tool-output_label':
    'Include tool output in handoff document',
  'setting_max-document-chars_label':
    'Maximum handoff document size (characters)',
  'setting_require-explicit-confirmation_label':
    'Require explicit confirmation before creating target session',
  preview_title: 'Review the handoff',
  preview_excluded: 'Excluded',
  preview_confirm: 'Confirm handoff',
  status_created: 'Handed off',
  status_picked_up: 'Picked up',
  status_failed: 'Not picked up',
  card_from: 'Continued from {{session}}',
  card_to: 'Continued in {{session}}',
  excluded_credential: 'Looks like a credential',
  excluded_no_access: 'No access to this file',
  excluded_too_large: 'Trimmed to fit document size limit',
  error_confirmation_required:
    'Explicit user confirmation is required before handoff.',
  error_permission_denied:
    'The extension does not have permission for this handoff.',
} as const;

// Namespace `extSharedNotes`: package `rox.shared-notes`.
export default {
  card_name: 'Shared Notes',
  card_summary:
    'Edit Markdown notes in conversations and review agent edits before they apply.',
  card_description:
    'Adds an editable Markdown note card to conversations and a proposals side panel. Agents propose block-scoped edits instead of overwriting directly. Multiple participants can accept independent proposals and undo the last edit without losing others.',
  help_overview:
    'Open a note or ask an agent to propose changes. Accept, reject, undo, or redo each block edit independently.',
  listing_first_run: 'Open shared notes',
  panel_proposals: 'Edit proposals',
  panel_settings: 'Shared Notes',
  action_review_proposals: 'Review edit proposals',
  command_open_notes: 'Open shared notes',
  tool_notes_read_title: 'Read shared note',
  tool_notes_propose_title: 'Propose note edit',
  tool_notes_resolve_title: 'Resolve note proposal',
  perm_sessions_read_reason:
    'Read the active session context to attach note cards and check access.',
  perm_messages_write_reason:
    'Insert or update the shared note card inside the conversation.',
  perm_documents_read_reason:
    'Read Markdown documents to compute block diffs for proposals.',
  perm_documents_write_reason:
    'Apply a proposed edit to a document only after you accept it.',
  'setting_agent-edits-require-review_label': 'Agent edits require review',
  'setting_agent-edits-require-review_help':
    'Keep agent changes as proposals until a participant accepts them.',
  'setting_autosave-delay-ms_label': 'Autosave delay (ms)',
  'setting_max-proposal-bytes_label': 'Maximum proposal size (bytes)',
  ui_accept: 'Accept',
  ui_reject: 'Reject',
  ui_undo: 'Undo',
  ui_redo: 'Redo',
  ui_status_pending: 'Proposed',
  ui_status_accepted: 'Accepted',
  ui_status_rejected: 'Rejected',
  ui_status_undone: 'Undone',
  ui_empty: 'No edit proposals for this note yet',
  ui_resolved_by: 'Resolved by {{actor}}',
  error_proposal_stale: 'The note changed after this proposal was created.',
  error_proposal_not_pending: 'This proposal is no longer pending.',
  error_version_conflict: 'The proposal changed. Reload it before continuing.',
  error_nothing_to_undo: 'This proposal has no accepted change to undo.',
  error_undo_conflict:
    'A later edit modified the same block. Selective undo is blocked.',
  error_forbidden: 'You do not have edit permission for this note.',
  error_proposal_too_large: 'Proposal exceeds the configured size limit.',
  diag_missing_sessions_read:
    'Shared Notes requires sessions.read to resolve note context.',
};

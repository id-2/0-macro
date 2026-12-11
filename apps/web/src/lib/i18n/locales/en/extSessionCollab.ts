// Namespace `extSessionCollab`: package `rox.agent.session-collab` (D14).
export default {
  card_name: 'Shared sessions',
  card_summary:
    'View-only, limited write, and fork sharing for agent sessions.',
  card_description:
    'Share an agent session with a teammate using view-only or limited-write access, and control separately whether they may create their own copy. Revoking access closes their stream and blocks re-entry immediately.',
  help_overview:
    'Open "Collaborate" on a session you own to manage viewer tiers, fork allowance, and audit history. Disabling the extension removes collaboration controls while keeping base sharing and existing copies intact.',
  listing_first_run: 'Create my copy of a shared session',
  action_collaborate: 'Collaborate',
  panel_collab: 'Session collaboration',
  panel_settings: 'Shared sessions',
  command_fork_session: 'Create my copy (Fork session)',
  keyword_fork: 'fork',
  keyword_share: 'share',
  tool_collab_status_title: 'Check collaboration status',
  perm_sessions_read_reason: 'Read the session and list who has access to it.',
  perm_sessions_write_reason:
    'Update share tiers, revoke access, or submit limited-write prompts.',
  perm_sessions_start_reason:
    'Create your own copy of a shared session when fork is allowed.',
  'setting_default-tier_label': 'Default access tier',
  'setting_default-tier_help': 'Initial access level when sharing a session.',
  'setting_allow-fork-by-default_label': 'Allow creating a copy by default',
  'setting_allow-fork-by-default_help':
    'Whether new shares permit teammates to fork finished history.',
  'setting_share-ttl-hours_label': 'Default share expiry (hours)',
  'setting_share-ttl-hours_help':
    'Hours until a share expires automatically (0 means no expiry, max 720).',
  'setting_max-active-shares_label': 'Maximum active shares per session',
  'setting_max-active-shares_help':
    'Upper bound on active collaborators per session, from 1 to 100.',
  tier_view: 'View only',
  tier_write: 'Limited write',
  switch_fork: 'Allow creating a copy',
  action_grant: 'Share access',
  action_fork: 'Create my copy',
  action_revoke: 'Revoke access',
  ui_user_placeholder: 'Collaborator user id...',
  ui_user_aria: 'Collaborator user id',
  ui_shares_heading: 'Active collaborators',
  ui_no_shares: 'No active shares for this session.',
  ui_audit_heading: 'Access audit log',
  ui_no_audit: 'No audit events recorded yet.',
  ui_open_session_first: 'Open an agent session to manage collaboration.',
  ui_fork_allowed_badge: 'Fork allowed',
  ui_fork_blocked_badge: 'Fork disabled',
  ui_diag_ok: 'Shared sessions is healthy.',
  error_write_refused: 'This share is view only.',
  error_fork_refused: 'The owner did not allow copies.',
  error_revoked: 'Access to this session was revoked.',
  error_expired: 'This share has expired.',
  error_permission_denied:
    'Required session permissions are missing for collaboration.',
  error_invalid_settings: 'Collaboration settings are out of allowed bounds.',
};

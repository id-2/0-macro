// Namespace `extAdvisor`: package `rox.advisor`.
export default {
  card_name: 'Advisor',
  card_summary: 'Independent review findings and approval risk notes.',
  card_description:
    'Inspect blocker, concern, and note findings with file:line references alongside an agent session or pending tool approval.',
  help_overview:
    'Filter findings by severity, acknowledge verified items, or dismiss false positives. Host approval controls remain authoritative.',
  panel_advisor: 'Advisor review',
  slot_advisor_approval_title: 'Advisor findings',
  tool_review_title: 'Advisor review pass',
  perm_sessions_read_reason:
    'Read session context and pending approval details to surface findings.',
  tab_all: 'All',
  tab_blocker: 'Blockers',
  tab_concern: 'Concerns',
  tab_note: 'Notes',
  severity_blocker: 'Blocker',
  severity_concern: 'Concern',
  severity_note: 'Note',
  status_open: 'Open',
  status_acked: 'Acknowledged',
  status_dismissed: 'Dismissed',
  action_ack: 'Acknowledge',
  action_dismiss: 'Dismiss',
  approval_heading: 'Advisor check',
  approval_blocker_alert:
    '{{count}} open blocker finding(s) affect this action.',
  approval_clear: 'No open blocker findings.',
  empty_findings: 'No review findings match this filter.',
  aria_advisor_panel: 'Advisor findings panel',
  aria_approval_slot: 'Advisor approval detail',
  toast_acked: 'Finding acknowledged',
  toast_dismissed: 'Finding dismissed',
  diag_missing_sessions_read: 'Permission sessions.read is revoked.',
};

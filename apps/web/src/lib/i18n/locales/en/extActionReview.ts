// Namespace `extActionReview`: package `rox.agent.action-review`.
export default {
  card_name: 'Action review',
  card_summary: 'Model risk recommendation before a tool call.',
  card_description:
    'Before an agent runs a tool, a model compares the call with your request and rates the risk. A risky call waits for your confirmation. Host policy always decides: a positive recommendation never unlocks a forbidden action.',
  help_overview:
    'Each review makes one extra model request. Host rules always override the reviewer: a forbidden write stays blocked even if the model recommends allow.',
  listing_task: 'Review risky tool calls before execution',
  listing_example:
    'Hold risky writes for owner approval while guaranteeing host policy refusals can never be bypassed.',
  listing_cap_advise:
    'Advisory risk classification (low, medium, high) before tool execution',
  listing_cap_hold: 'Optional hold turns risky calls into owner confirmation',
  listing_cap_host_wins:
    'Host policy always wins: model allow never bypasses a host refusal',
  listing_first_run: 'Open action review panel',
  kw_review: 'review',
  kw_safety: 'safety',
  kw_approval: 'approval',
  tool_review_status_title: 'Action review status',
  panel_review: 'Action review',
  panel_settings: 'Action review',
  perm_sessions_read_reason:
    'Inspect pending tool calls and session context for risk evaluation.',
  perm_model_call_reason:
    'Ask a model for an advisory risk recommendation before tool execution.',
  setting_mode_label: 'What to do with a risky call',
  setting_mode_help:
    'Choose whether a deny recommendation only displays a note or holds the call for confirmation.',
  setting_mode_recommend: 'Show recommendation only',
  setting_mode_hold: 'Show recommendation and ask me',
  'setting_reviewed-tools_label': 'Tools to review',
  'setting_reviewed-tools_help':
    'Limit reviews to write/external calls or review every tool call.',
  'setting_reviewed-tools_write': 'Write and external tools only',
  'setting_reviewed-tools_all': 'All tool calls',
  'setting_fail-closed_label': 'Ask owner if reviewer fails',
  'setting_fail-closed_help':
    'When enabled, malformed or timed-out reviewer responses hold the call for owner confirmation.',
  ui_no_reviews: 'No reviewed tool calls in this session yet.',
  ui_host_wins_note:
    'Host security rules always apply. A model allow never unlocks a forbidden action.',
  ui_effective_run: 'Allowed',
  ui_effective_prompt: 'Held for confirmation',
  ui_effective_refuse: 'Blocked by host policy',
  aria_review_card: 'Action review verdict summary',
  aria_review_panel: 'Action review side panel',
  aria_settings_page: 'Action review settings',
  diag_sessions_read_missing: 'Permission sessions.read is revoked.',
  diag_model_call_missing:
    'Permission model.call is revoked; action review cannot evaluate calls.',
  error_failed:
    'The review did not finish. The call waits for your confirmation.',
  error_denied: 'The review advised against this call: {{reason}}',
  advisor_policy_title: 'Action review policy advisor',
  slot_approval_detail_title: 'Action review risk detail',
  ui_tab_reviews: 'Reviews',
  ui_tab_rules: 'Advisor rules',
  ui_risk_low: 'Low risk',
  ui_risk_medium: 'Medium risk',
  ui_risk_high: 'High risk',
  ui_risk_unknown: 'Unrated',
  ui_host_verdict_label: 'Host policy',
  ui_effective_verdict_label: 'Effective',
  ui_fail_closed_badge: 'Fail-closed (500 ms)',
  ui_diff_heading: 'Call summary diff',
  ui_rules_heading: 'Monotonic narrowing rules',
  ui_rules_hint:
    'Rules may only warn or hold a call for confirmation. No rule can weaken a host refusal or prompt.',
  ui_rule_pattern_label: 'Tool pattern',
  ui_rule_pattern_placeholder: 'e.g. write_* or shell',
  ui_rule_risk_label: 'Risk level',
  ui_rule_action_label: 'Advisor action',
  ui_rule_action_warn: 'Warn only',
  ui_rule_action_hold: 'Hold for confirmation',
  ui_rule_reason_label: 'Reason',
  ui_rule_reason_placeholder: 'Why this call needs attention',
  ui_rule_add: 'Add rule',
  ui_rule_remove: 'Remove',
  ui_rule_enabled: 'Rule enabled',
  ui_rule_empty: 'No custom advisor rules configured.',
  ui_rule_saved: 'Advisor rules updated.',
  ui_rule_invalid: 'Enter a valid tool pattern and reason for hold rules.',
  ui_rule_matched: 'Matched rule: {{pattern}}',
  ui_approval_summary_label: 'Pending approval summary',
  aria_approval_detail: 'Action review approval detail',
  aria_advisor_rules: 'Before-tool-call advisor rules editor',
};

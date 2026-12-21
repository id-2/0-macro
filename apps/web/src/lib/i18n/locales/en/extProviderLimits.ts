// Namespace `extProviderLimits`: package `rox.provider-limits`.
export default {
  card_name: 'Provider limits',
  card_summary: 'Remaining quota, source, and reset time per provider.',
  card_description:
    'Displays each connected provider quota side by side in a compact strip with remaining percentage, reading source, and reset time. When a provider has no reading, it shows an unknown value and the last updated time instead of inventing zero.',
  help_overview:
    'A provider shows Unknown until a reading is received. API credentials are referenced only by an opaque host secret reference.',
  listing_first_run: 'Open provider limits strip',
  panel_limits: 'Provider limits',
  panel_settings: 'Provider limits',
  command_refresh: 'Refresh provider limits',
  perm_connections_use_reason:
    'List connected providers and read their quota snapshots.',
  perm_network_connect_reason:
    'Read DeepSeek account balance from api.deepseek.com.',
  perm_secrets_use_reason:
    'Authorize the balance request with an opaque secret reference applied by the host. The extension never sees the secret.',
  setting_compact_window_label: 'Window in compact view',
  setting_warn_at_label: 'Warning threshold (%)',
  setting_deepseek_ref_label: 'DeepSeek secret reference',
  setting_deepseek_ref_help:
    'Opaque secret reference ID managed by Rox; raw keys are rejected.',
  setting_deepseek_budget_label: 'DeepSeek top-up budget (USD)',
  window_weekly: 'Weekly',
  window_five_hour: 'Five-hour',
  value_unknown: 'Unknown',
  value_left: '{{percent}}% left',
  value_resets: 'Resets {{time}}',
  value_last_update: 'Last update: {{time}}',
  value_never: 'never',
  value_source: 'Source: {{source}}',
  level_normal: 'Normal',
  level_warn: 'Warning',
  level_critical: 'Critical',
  level_unknown: 'Unknown',
  error_key_rejected: 'The provider rejected the credential.',
  error_no_permission:
    'Network or secret access for this provider is not granted.',
  error_unreachable:
    'The provider did not answer. Showing the last known reading.',
  diag_no_permissions: 'No provider reading permissions are granted.',
  diag_raw_secret_rejected:
    'Configured reference looks like a raw API key instead of an opaque secret reference.',
  ui_refresh_done: 'Provider limits refreshed',
  ui_no_providers: 'No connected providers configured',
};

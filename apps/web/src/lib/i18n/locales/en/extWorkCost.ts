// English messages for `rox.work-cost` (namespace `extWorkCost`).
export default {
  card_name: 'Work cost',
  card_summary: 'Cost of a step, a whole session and its child tasks.',
  card_description:
    'Shows what each step of an agent session cost, the session total and the total with child tasks. Every figure names the tariff version and currency and splits cached tokens. A shared child task is counted once. Models without a known price are explicitly marked as unpriced.',
  help_overview:
    'Figures come strictly from Rox usage and effective pricing records. They are not an invoice.',
  listing_first_run: 'Open work cost',
  panel_cost: 'Work cost',
  panel_settings: 'Work cost',
  action_show_cost: 'Show work cost',
  tool_cost_status_title: 'Inspect session work cost',
  perm_sessions_read_reason:
    'Read your agent session usage records, effective tariff version and child session links.',
  perm_profile_read_reason:
    'Read profile pricing metadata and display currency preferences.',
  'setting_show-chip_label': 'Show the cost chip',
  'setting_chip-shows_label': 'Chip shows',
  'setting_chip-shows_total_step': 'Total and last step',
  'setting_chip-shows_total': 'Total only',
  'setting_display-currency_label': 'Display currency',
  currency_usd: 'USD',
  currency_rub: 'RUB',
  currency_eur: 'EUR',
  'setting_exchange-rate_label': 'Exchange rate to USD (manual)',
  'setting_session-budget-usd_label': 'Session budget (USD)',
  'setting_budget-includes-children_label': 'Count child tasks in the budget',
  'setting_budget-alerts_label': 'Budget alerts at 80% and 100%',
  'setting_show-cache-split_label': 'Show cached token cost split',
  label_unpriced: 'Price unknown',
  label_partial: 'Partial: some calls have no price',
  label_tariff_version: 'Tariff version {{version}}',
  label_session_total: 'Session: {{amount}} {{currency}}',
  label_family_total: 'With children: {{amount}} {{currency}}',
  label_cache_split: 'Cache read {{read}} / write {{write}} {{currency}}',
  error_permission_denied: 'Access to usage records is not granted.',
  error_pricing_unavailable:
    'Tariff could not be read. Showing tokens without cost.',
} as const;

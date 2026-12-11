// Namespace `extSessionSearch`: package `rox.session-search` (D02).
export default {
  card_name: 'Session search',
  card_summary: 'Find earlier agent sessions by phrase, within your access.',
  card_description:
    'Lets you and the agent search earlier sessions by phrase and jump directly to the matched message. Results and autocomplete suggestions come only from sessions you can already open.',
  help_overview:
    'Use the search command or let the agent call session search tools. Foreign sessions never appear in results or suggestions, and built-in Rox search remains available if disabled.',
  listing_first_run: 'Open session search',
  panel_results: 'Session search',
  panel_settings: 'Session search',
  command_open_search: 'Search past sessions',
  keyword_search: 'search',
  keyword_history: 'history',
  tool_session_search_title: 'Search past sessions',
  tool_session_event_search_title: 'Search session messages',
  tool_session_event_read_title: 'Read matched message',
  perm_sessions_read_reason:
    'Find earlier messages by phrase in sessions you can already open.',
  'setting_max-search-results_label': 'Maximum results',
  'setting_max-search-results_help':
    'Upper bound on returned matches per query, from 1 to 100.',
  'setting_search-timeout-ms_label': 'Search timeout (ms)',
  'setting_search-timeout-ms_help':
    'Maximum time to wait for search results, from 1000 to 30000 ms.',
  setting_scope_label: 'Search scope',
  setting_scope_help:
    'Limit matches to the current project or search across all sessions you can open.',
  setting_scope_same_project: 'Same project only',
  setting_scope_all_accessible: 'All accessible sessions',
  'setting_highlight-context-lines_label': 'Context lines around match',
  'setting_highlight-context-lines_help':
    'Number of surrounding lines shown in previews, from 1 to 10.',
  ui_query_placeholder: 'Search messages in past sessions...',
  ui_query_aria: 'Search past sessions by phrase',
  ui_search_button: 'Search',
  ui_suggestions_label: 'Suggestions',
  ui_results_count: '{{count}} matches',
  ui_jump_to_message: 'Jump to message',
  ui_selected_message: 'Selected message {{messageId}} in {{sessionId}}',
  ui_empty_results: 'Nothing found. Narrow the phrase or widen the scope.',
  ui_capped_results: 'Too many results. Narrow the phrase.',
  ui_recent_queries: 'Recent searches',
  ui_clear_recent: 'Clear recent searches',
  ui_scope_badge: 'Scope: {{scope}}',
  ui_diag_ok: 'Session search is healthy.',
  error_not_found: 'Nothing found or session unavailable.',
  error_permission_denied:
    'Session read permission is required to search past sessions.',
  error_invalid_settings: 'Search settings are out of allowed bounds.',
};

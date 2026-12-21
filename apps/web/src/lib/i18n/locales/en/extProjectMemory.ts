// English messages for `rox.project-memory` (namespace `extProjectMemory`).
export default {
  card_name: 'Project Memory',
  card_summary:
    'Keep long-term project knowledge with its source, shared by every agent of the project.',
  card_description:
    'Agents save facts, decisions and procedures into the memory of the current project. Each record keeps its source and author. Any agent of the same project can retrieve it; neighboring projects never see it. Deleted records are excluded from all future retrieval.',
  help_overview:
    'Ask an agent to remember a fact or use Remember in project on a message. Memory is isolated strictly per project.',
  listing_first_run: 'Open project memory',
  panel_memory: 'Project memory',
  panel_settings: 'Project Memory',
  action_remember: 'Remember in project',
  tool_search_title: 'Search project memory',
  tool_add_title: 'Save project memory',
  tool_get_title: 'Read project memory record',
  tool_forget_title: 'Delete project memory record',
  perm_sessions_read_reason:
    'Resolve the current session project and attach the project memory catalog.',
  perm_documents_read_reason:
    'Read project metadata to display memory inside a project.',
  perm_messages_read_reason:
    'Capture the selected message reference as record provenance.',
  'setting_inject-catalog_label': 'Add a memory summary to agent instructions',
  'setting_catalog-max-chars_label': 'Catalog summary size limit (characters)',
  'setting_catalog-max-chars_help':
    'Maximum characters injected into agent instructions (500 to 3900).',
  'setting_agents-may-write_label': 'Agents may save records',
  'setting_max-results_label': 'Default search result limit',
  'setting_max-results_help':
    'Maximum records returned per search call by default (5 to 100).',
  kind_fact: 'Fact',
  kind_preference: 'Preference',
  kind_decision: 'Decision',
  kind_procedure: 'Procedure',
  kind_episode: 'Episode',
  kind_reference: 'Reference',
  ui_empty: 'No project memory records yet.',
  ui_open_project_first: 'Open a project to view its memory.',
  ui_delete_record: 'Delete record',
  ui_source_label: 'Source: {{source}}',
  error_project_context_required: 'Open a project to use project memory.',
  error_name_exists: 'A record with this name already exists in the project.',
  error_not_found_in_scope: 'Memory record was not found in this project.',
  error_secret_detected: 'The text looks like a secret. Nothing was saved.',
  error_unsafe_content:
    'The text looks like a prompt injection. Nothing was saved.',
  error_version_conflict:
    'The record changed concurrently. Read it again and retry.',
  error_permission_denied:
    'The extension does not have permission for this action.',
} as const;

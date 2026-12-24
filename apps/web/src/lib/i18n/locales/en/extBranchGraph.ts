export default {
  card_name: 'Branch Graph',
  card_summary:
    'Visualize commit and branch topology with lane layout, ahead/behind counts, and diff previews.',
  card_description:
    'Draws a deterministic SVG commit DAG with merge and cycle detection, branch ahead/behind badges, and inline DiffView commit previews inside a split pane.',
  help_overview:
    'Select a commit node or row to preview its diff. Use the project header action to open the graph in a split pane.',
  panel_graph: 'Branch graph',
  slot_header_action: 'Graph',
  tool_inspect_title: 'Inspect branch graph',
  perm_projects_read_reason:
    'Read project repository metadata and show the header graph button.',
  perm_files_read_reason:
    'Inspect commit metadata and unified patches for the selected commit.',
  setting_max_commits_label: 'Maximum commits to render',
  setting_show_remote_refs_label: 'Show remote branch refs',
  action_refresh: 'Refresh',
  action_open_graph: 'Graph',
  filter_all: 'All refs',
  filter_local: 'Local',
  filter_remote: 'Remote',
  label_search_placeholder: 'Filter by commit, author, or branch',
  label_search: 'Filter commits',
  label_ahead: '+{{count}} ahead',
  label_behind: '-{{count}} behind',
  label_merge: 'Merge',
  label_cycle_detected: 'Cycle detected in {{count}} commit(s)',
  label_commit_preview: 'Commit preview',
  label_no_diff: 'No unified diff cached for this commit.',
  label_empty_title: 'No commits in graph yet.',
  label_empty_description:
    'Commit history appears here once loaded for the active project.',
  label_graph_aria: 'Commit topology graph',
  label_select_commit: 'Select a commit to preview its diff.',
} as const;

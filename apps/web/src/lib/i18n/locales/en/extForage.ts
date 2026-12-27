// Namespace `extForage`: package `rox.forage`.
export default {
  card_name: 'Forage research',
  card_summary: 'Primary-source snapshots, bounded crawls, and inline cites.',
  card_description:
    'Capture immutable HTTPS source snapshots with content hashes, track bounded crawl jobs, inspect snapshot diffs, and render safe inline ::forage-cite directives.',
  help_overview:
    'Select snapshots to inspect changes in DiffView. Inline citations only open strict https:// URLs and block insecure schemes.',
  panel_forage: 'Forage snapshots',
  slot_forage_cite_title: 'Forage citation',
  tool_search_title: 'Search primary sources',
  tool_fetch_title: 'Fetch HTTPS snapshot',
  tool_diff_title: 'Diff snapshots',
  perm_messages_read_reason: 'Render ::forage-cite directives inside messages.',
  perm_documents_read_reason:
    'Read saved source snapshots when computing diffs.',
  perm_network_connect_reason:
    'Fetch allowlisted HTTPS primary sources for research.',
  tab_snapshots: 'Snapshots',
  tab_crawls: 'Crawls',
  tab_diff: 'Snapshot diff',
  crawl_running: 'Running',
  crawl_completed: 'Completed',
  crawl_cancelled: 'Cancelled',
  label_hash: 'SHA-256',
  label_pages: '{{done}}/{{max}} pages',
  cite_label: 'Source citation',
  cite_lines: 'Lines {{lines}}',
  cite_open: 'Open source',
  cite_blocked_url: 'Blocked unsafe address',
  empty_snapshots: 'No snapshots captured yet.',
  aria_forage_panel: 'Forage research panel',
  aria_cite_directive: 'Forage inline citation',
  diag_missing_messages_read: 'Permission messages.read is revoked.',
  diag_missing_network_connect: 'Permission network.connect is revoked.',
};

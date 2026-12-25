// Namespace `extEvolve`: package `rox.evolve`.
export default {
  card_name: 'Evolve knowledge',
  card_summary: 'External wiki, rule overlays, and candidate queue.',
  card_description:
    'Browse external knowledge wiki pages and rule overlays with provenance tags. Review queued candidates to approve, reject, or defer them into durable storage.',
  help_overview:
    'Use the Wiki & Rules tab to search accepted entries by provenance, and review queued learnings in the Candidates tab.',
  panel_evolve: 'Evolve knowledge',
  tool_recall_title: 'Recall evolve knowledge',
  tool_record_title: 'Record evolve candidate',
  tool_closeout_title: 'Closeout candidate decision',
  perm_memory_read_reason:
    'Read external wiki entries, rule overlays, and review queue items.',
  perm_memory_write_reason:
    'Queue new knowledge candidates and record approve/reject/defer decisions.',
  tab_wiki: 'Wiki & rules',
  tab_candidates: 'Candidates',
  kind_wiki: 'Wiki',
  kind_rule: 'Rule overlay',
  status_pending: 'Pending',
  status_approved: 'Approved',
  status_rejected: 'Rejected',
  status_deferred: 'Deferred',
  action_approve: 'Approve',
  action_reject: 'Reject',
  action_defer: 'Defer',
  label_provenance: 'Source',
  empty_entries: 'No wiki pages or rule overlays yet.',
  empty_candidates: 'No pending candidates in the queue.',
  aria_evolve_panel: 'Evolve knowledge panel',
  toast_candidate_updated: 'Candidate marked {{status}}',
  diag_missing_memory_read: 'Permission memory.read is revoked.',
  diag_missing_memory_write: 'Permission memory.write is revoked.',
};

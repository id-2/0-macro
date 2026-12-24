// Namespace `extOpenspecReview`: package `rox.openspec-review`.
export default {
  card_name: 'OpenSpec Review',
  card_summary:
    'Inspect proposed spec patches with severity badges and guarded state transitions.',
  card_description:
    'Adds an OpenSpec review side panel with unified and split diff inspection, severity badges (blocker, major, minor, nit), an explicit apply/dismiss/resolve/reopen state machine guarded by optimistic revisions, and safe Markdown summary export.',
  help_overview:
    'Select a specification document to review proposed patches, filter by status or severity, apply or dismiss findings safely, and export a sanitized Markdown summary.',
  listing_first_run: 'Open OpenSpec review',
  panel_openspec_review: 'OpenSpec review',
  action_review_spec: 'Review OpenSpec',
  tool_list_comments_title: 'List OpenSpec review comments',
  tool_apply_comment_title: 'Apply or transition OpenSpec comment',
  perm_documents_read_reason:
    'Read specification documents and review threads.',
  perm_documents_write_reason:
    'Persist comment status transitions and resolution notes.',
  perm_projects_read_reason:
    'Open the OpenSpec review panel in project context.',
  'setting_require-revision-match_label': 'Require revision match',
  'setting_require-revision-match_help':
    'Reject transitions when the comment revision changed since it loaded.',
  'setting_default-severity-filter_label': 'Default severity filter',
  'setting_default-severity-filter_help':
    'Initial severity filter applied when opening the review panel.',
  ui_tab_reviews: 'Reviews',
  ui_tab_export: 'Export',
  ui_status_open: 'Open',
  ui_status_applied: 'Applied',
  ui_status_dismissed: 'Dismissed',
  ui_status_resolved: 'Resolved',
  ui_status_all: 'All',
  ui_severity_all: 'All severities',
  ui_severity_blocker: 'Blocker',
  ui_severity_major: 'Major',
  ui_severity_minor: 'Minor',
  ui_severity_nit: 'Nit',
  ui_action_apply: 'Apply',
  ui_action_dismiss: 'Dismiss',
  ui_action_resolve: 'Resolve',
  ui_action_reopen: 'Reopen',
  ui_action_open_spec: 'Open spec',
  ui_action_copy_export: 'Copy Markdown',
  ui_open_spec_title: 'Open an OpenSpec document',
  ui_open_spec_placeholder: 'Specification id',
  ui_empty_comments: 'No OpenSpec comments match the current filters.',
  ui_note_label: 'Resolution note',
  ui_note_placeholder: 'Optional rationale for this transition',
  ui_author_label: 'By {{author}}',
  ui_revision_label: 'r{{revision}}',
  ui_blockers_label: '{{count}} blocker(s)',
  ui_toast_applied: 'Proposed patch marked applied.',
  ui_toast_dismissed: 'Comment dismissed.',
  ui_toast_resolved: 'Comment resolved.',
  ui_toast_reopened: 'Comment reopened.',
  ui_toast_copied: 'Markdown summary copied.',
  error_invalid_spec_id:
    'Specification id is empty or contains unsafe characters.',
  error_comment_not_found: 'The OpenSpec review comment could not be found.',
  error_revision_conflict:
    'The comment revision changed. Reload before transitioning.',
  error_invalid_transition:
    'That transition is not allowed from the current comment status.',
  error_invalid_note: 'Resolution note exceeds the maximum allowed length.',
  diag_missing_documents_read:
    'OpenSpec Review requires documents.read to load spec threads.',
  diag_missing_documents_write:
    'OpenSpec Review requires documents.write to transition comments.',
  diag_missing_projects_read:
    'OpenSpec Review requires projects.read to attach to project views.',
} as const;

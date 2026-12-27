// Namespace `extDocReview`: package `rox.doc-review`.
export default {
  card_name: 'Document Review',
  card_summary:
    'Manage anchored review threads across Markdown, PDF, Office, and HTML files.',
  card_description:
    'Tracks review comments anchored to lines, pages, slides, spreadsheet cells, and selectors across .md, .pdf, .docx, .pptx, .xlsx, and .html documents. Supports replies, resolve and reopen transitions, validated comment-bundle imports, and structured Markdown or JSON exports.',
  help_overview:
    'Open a document or file to inspect anchored comments, filter by status, reply or resolve threads, import validated comment bundles, and export a summary.',
  listing_first_run: 'Open document review',
  panel_doc_review: 'Document review',
  slot_doc_review_action: 'Review comments',
  tool_list_comments_title: 'List document review comments',
  tool_resolve_comment_title: 'Resolve or reply to review comment',
  tool_export_review_title: 'Export document review summary',
  perm_documents_read_reason:
    'Read document metadata and content to show anchored review threads.',
  perm_documents_write_reason:
    'Persist replies, status changes, and imported comment bundles.',
  perm_attachments_read_reason:
    'Display review threads and pane actions for attached files.',
  'setting_default-export-format_label': 'Default export format',
  'setting_default-export-format_help':
    'Choose whether review summaries export as Markdown or JSON by default.',
  setting_export_format_markdown: 'Markdown',
  setting_export_format_json: 'JSON',
  'setting_max-import-bytes_label': 'Maximum import bundle size (bytes)',
  'setting_max-import-bytes_help':
    'Reject imported PDF or comment bundles larger than this byte limit.',
  ui_tab_threads: 'Threads',
  ui_tab_import: 'Import',
  ui_tab_export: 'Export',
  ui_filter_open: 'Open',
  ui_filter_resolved: 'Resolved',
  ui_filter_all: 'All',
  ui_status_open: 'Open',
  ui_status_resolved: 'Resolved',
  ui_action_reply: 'Reply',
  ui_action_resolve: 'Resolve',
  ui_action_reopen: 'Reopen',
  ui_action_add_comment: 'Add comment',
  ui_action_import: 'Import bundle',
  ui_action_copy_export: 'Copy summary',
  ui_action_open_doc: 'Open document',
  ui_open_doc_title: 'Open a document for review',
  ui_open_doc_placeholder: 'Document id or filename',
  ui_empty_comments: 'No review comments match the current filter.',
  ui_anchor_label: 'Anchor',
  ui_format_label: 'Format',
  ui_author_label: 'By {{author}}',
  ui_revision_label: 'r{{revision}}',
  ui_reply_placeholder: 'Write a reply',
  ui_comment_body_label: 'Comment',
  ui_comment_body_placeholder: 'Describe the requested change',
  ui_anchor_value_label: 'Location',
  ui_anchor_value_placeholder: 'e.g. 12, page 3, slide 2, Sheet1!B4, or #intro',
  ui_import_label: 'Comment bundle JSON',
  ui_import_placeholder: '{"sourcePath":"spec.pdf","comments":[...]}',
  ui_import_help:
    'Bundles are checked for size, format, anchor bounds, and unsafe file paths before saving.',
  ui_export_format_label: 'Export format',
  ui_toast_comment_added: 'Review comment added.',
  ui_toast_reply_added: 'Reply added.',
  ui_toast_resolved: 'Comment resolved.',
  ui_toast_reopened: 'Comment reopened.',
  ui_toast_imported: 'Imported {{count}} comment(s).',
  ui_toast_copied: 'Review summary copied.',
  error_invalid_document_id:
    'Document id is empty or contains unsafe characters.',
  error_invalid_comment:
    'Comment text is required and must fit the size limit.',
  error_invalid_anchor: 'Anchor location is invalid for the selected format.',
  error_comment_not_found: 'The review comment could not be found.',
  error_revision_conflict:
    'The comment changed since it loaded. Reload before trying again.',
  error_bundle_too_large: 'Comment bundle exceeds the configured size limit.',
  error_bundle_malformed:
    'Comment bundle is not valid JSON or lacks required fields.',
  error_bundle_unsafe_path:
    'Comment bundle source path was rejected for safety.',
  diag_missing_documents_read:
    'Document Review requires documents.read to load review threads.',
  diag_missing_documents_write:
    'Document Review requires documents.write to save replies and status updates.',
  diag_missing_attachments_read:
    'Document Review requires attachments.read to show actions on attached files.',
} as const;

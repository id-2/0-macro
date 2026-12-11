// Namespace `extOfficeReadonly`: package `rox.office-readonly`.
export default {
  card_name: 'Office documents (read-only)',
  card_summary:
    'Preview DOCX, XLSX, and PPTX files without modifying the source file.',
  card_description:
    'Adds a read-only viewer for Word (DOCX), Excel (XLSX), and PowerPoint (PPTX) documents with editing disabled and no sync session. Source files remain strictly unchanged. Unsupported platforms open a PDF or download fallback.',
  help_overview:
    'Read-only mode never writes back to the source file or starts a collaborative editing session.',
  listing_first_run: 'Preview a local Office file read-only',
  action_open: 'Open read-only',
  panel_viewer: 'Office read-only viewer',
  command_open_file: 'View an Office file from this computer',
  panel_settings: 'Office documents',
  tool_inspect_title: 'Inspect Office file read-only',
  perm_documents_read_reason:
    'Read the bytes of the Office document you open for preview.',
  perm_files_read_reason:
    'Read a user-picked local Office file without importing or changing it.',
  setting_default_open_label: 'Default open mode for Office files',
  setting_fallback_label: 'Fallback mode on unsupported platforms',
  open_ask: 'Ask each time',
  open_readonly: 'Read-only preview',
  open_editor: 'Full Rox editor',
  fallback_pdf: 'Show PDF fallback',
  fallback_download: 'Offer file download',
  badge_readonly: 'Read-only',
  ui_fallback_banner: 'Showing fallback mode ({{mode}}): {{reason}}',
  ui_source_hash: 'Source SHA-256: {{hash}}',
  ui_no_document: 'Select a DOCX, XLSX, or PPTX file to preview read-only.',
  error_unsupported_platform:
    'This platform cannot run the native Office viewer. Fallback mode is active.',
  error_unsupported_format: 'Only DOCX, XLSX, and PPTX files are supported.',
  error_render_failed:
    'The viewer failed to render this document. Fallback mode is active.',
  error_permission: 'Read access to this file is not granted.',
  diag_no_read_permission: 'Neither documents.read nor files.read is granted.',
};

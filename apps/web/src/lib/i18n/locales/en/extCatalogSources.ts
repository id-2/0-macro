// Namespace `extCatalogSources`: package `rox.ext-catalog-sources` (Wave-1 label `rox.ext.catalog-sources`).
export default {
  card_name: 'Catalog sources',
  card_summary:
    'Import signed external extension indexes into the curator drafts queue.',
  card_description:
    'Adds signed third-party extension index sources for curators. Every verified entry is staged strictly as a draft for curator review — nothing is auto-published or installable directly. Disabling this extension keeps the main Rox Marketplace working.',
  help_overview:
    'Configure each source URL with its pinned Ed25519 public key. Invalid or missing signatures are rejected before any draft is created.',
  listing_first_run: 'Open curator drafts queue',
  panel_settings: 'Catalog sources',
  panel_drafts: 'Curator drafts (external)',
  command_import: 'Import signed index into curator drafts',
  tool_read_title: 'List catalog sources and drafts',
  perm_network_connect_reason:
    'Download the signed index file and its detached Ed25519 signature.',
  perm_profile_read_reason:
    'Read configured external catalog sources and staged drafts.',
  perm_profile_write_reason:
    'Save external catalog source definitions and pinned public keys.',
  perm_catalog_propose_reason:
    'Submit verified external extension entries as curator drafts without publishing or installing them.',
  setting_sources_label: 'Signed index sources',
  setting_sources_help:
    'List of HTTPS index URLs paired with pinned Ed25519 public keys.',
  setting_max_bytes_label: 'Maximum index size (bytes)',
  setting_timeout_label: 'Fetch timeout (ms)',
  ui_draft_badge: 'Draft (curator review required)',
  ui_no_drafts: 'No external index drafts staged yet',
  ui_source_hash: 'Content hash: {{hash}}',
  ui_import_requested: 'Signed index import staged into curator drafts',
  error_signature_invalid:
    'The index signature does not match the pinned key. Nothing was imported.',
  error_signature_missing:
    'The index has no detached signature. Nothing was imported.',
  error_not_curator: 'Only a curator can import an external index.',
  error_fetch_failed: 'The index could not be downloaded.',
  error_too_large: 'The index exceeds the maximum allowed size.',
  diag_no_network:
    'Network permission is not granted; external index imports are disabled.',
  diag_invalid_source_url:
    'One or more configured source URLs are not valid HTTPS endpoints.',
};

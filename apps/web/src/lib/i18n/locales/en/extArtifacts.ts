// English messages for `rox.artifacts` (namespace `extArtifacts`).
export default {
  card_name: 'Artifacts gallery',
  card_summary:
    'Published artifacts gallery with strict https-only link validation.',
  card_description:
    'Collect published reports, decks, specs, and bundles linked from agent sessions and documents. Non-https URLs are blocked before saving or rendering.',
  help_overview:
    'Only https:// URLs are accepted. Filter published artifacts by kind or search query.',
  panel_artifacts_title: 'Artifacts',
  slot_meta_title: 'Artifact count badge',
  perm_messages_read_reason:
    'Show the number of linked artifacts in chat message metadata.',
  kind_report: 'Report',
  kind_deck: 'Deck',
  kind_spec: 'Spec',
  kind_bundle: 'Bundle',
  filter_all: 'All',
  action_publish: 'Add artifact',
  placeholder_artifact_title: 'Artifact title',
  placeholder_artifact_url: 'https://example.com/report',
  placeholder_search: 'Search artifacts',
  aria_artifact_title: 'Artifact title',
  aria_artifact_kind: 'Artifact kind',
  aria_artifact_version: 'Artifact version',
  aria_artifact_url: 'Artifact https URL',
  aria_filter_kind: 'Filter artifacts by kind',
  aria_search_artifacts: 'Search published artifacts',
  badge_artifacts_count: '{{count}} artifacts',
  status_added: 'Artifact added',
  error_empty_title: 'Enter an artifact title first.',
  error_https_only: 'Only valid https:// URLs are allowed.',
  error_permission_denied:
    'Permission messages.read is required for artifact metadata.',
  empty_title: 'No published artifacts',
  empty_body: 'Add an https:// artifact above to start the gallery.',
} as const;

// Namespace `extAnimation`: package `rox.animation`.
export default {
  card_name: 'Scene Animation Studio',
  card_summary:
    'Validate, play, and export .scene.json step-based explainer diagrams.',
  card_description:
    'Renders ::scene message directives and a split studio panel with safe declarative SVG playback, step scrubbing, validation diagnostics, and zero-CDN standalone HTML export.',
  help_overview:
    'Insert a standalone ::scene{file="diagram.scene.json"} directive or open Scene Animation Studio to edit, validate, scrub, and export diagrams.',
  listing_first_run: 'Open animation studio',
  slot_directive_title: 'Scene diagram directive',
  panel_title: 'Animation Studio',
  tool_validate_title: 'Validate scene JSON',
  tool_export_html_title: 'Export standalone HTML',
  perm_messages_read_reason:
    'Render ::scene directives inside Markdown messages.',
  setting_step_duration_label: 'Step duration (ms)',
  setting_step_duration_help:
    'Time each diagram step stays active during playback.',
  ui_action_play: 'Play',
  ui_action_pause: 'Pause',
  ui_action_prev: 'Previous step',
  ui_action_next: 'Next step',
  ui_action_validate: 'Validate',
  ui_action_export: 'Export HTML',
  ui_step_label: 'Step {{current}} of {{total}}',
  ui_scrubber_label: 'Diagram step',
  ui_editor_label: 'Scene JSON',
  ui_valid_badge: 'Valid',
  ui_invalid_badge: 'Invalid',
  ui_stats: '{{nodes}} nodes, {{edges}} edges, {{steps}} steps',
  ui_empty_steps: 'No steps defined in this scene.',
  ui_exported_label: 'Exported standalone HTML ({{bytes}} bytes, zero CDN)',
  ui_directive_blocked: 'Invalid ::scene directive path.',
  ui_directive_open_studio: 'Open in Studio',
  ui_directive_file: 'Scene file: {{file}}',
  ui_directive_height: 'Height: {{height}}px',
  ui_notice_exported: 'Standalone HTML exported with strict CSP.',
  ui_error_invalid_json: 'Scene JSON could not be parsed.',
  ui_error_export_blocked: 'Fix validation errors before exporting HTML.',
  diag_missing_messages_read: 'Message read permission is revoked.',
};

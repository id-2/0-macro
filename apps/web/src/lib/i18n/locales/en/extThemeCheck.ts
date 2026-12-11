// Namespace `extThemeCheck`: package `rox.theme-check`.
export default {
  card_name: 'Theme Check',
  card_summary:
    'Preview Rox design tokens, surfaces, states, and WCAG contrast without changing your main theme.',
  card_description:
    'Displays Rox semantic tokens, sample surfaces, and interactive states alongside WCAG contrast ratios for each pair. Your active theme setting is never modified; closing the preview restores all original tokens.',
  help_overview:
    'Close the preview panel or disable the extension to restore your original theme immediately.',
  listing_first_run: 'Open Theme Check',
  panel_theme_check: 'Theme Check',
  panel_settings: 'Theme Check',
  command_open_theme_check: 'Open Theme Check',
  perm_profile_read_reason:
    'Read the profile theme catalog to preview tokens and compute contrast.',
  setting_threshold_label: 'Contrast threshold',
  setting_threshold_aa45: 'WCAG AA (4.5:1)',
  setting_threshold_aaa70: 'WCAG AAA (7.0:1)',
  'setting_apply-preview-to-app_label': 'Preview across the current window',
  'setting_apply-preview-to-app_help':
    'Temporarily preview tokens on the window root until the panel closes.',
  'setting_include-large-text_label': 'Also check large-text pairs (3.0:1)',
  ui_surfaces: 'Surfaces and states',
  ui_token_sheet: 'Token contrast sheet',
  ui_problems: 'Contrast problems',
  ui_no_problems: 'All checked token pairs meet the threshold',
  ui_low_contrast: 'Low contrast: {{ratio}} of {{threshold}} required',
  ui_close_preview: 'Close preview',
  error_theme_invalid:
    'This theme failed ThemeV3 validation and cannot be previewed.',
  error_color_unparsed: 'This color value could not be parsed.',
  error_owner_conflict:
    'Another preview session currently owns the window preview.',
  diag_preview_stuck:
    'An active preview was still open and can be restored safely.',
};

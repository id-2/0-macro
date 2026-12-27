// Namespace `extFonts`: package `rox.fonts`.
export default {
  card_name: 'Chat Typography Presets',
  card_summary:
    'Adjustable chat font family, monospace family, size, and line-height using reversible CSS tokens.',
  card_description:
    'Provides safe, local font stack presets and sizing sliders for chat messages and inline code blocks via the chat-surface styleSlot. No external font URLs are loaded, and disabling restores stock typography.',
  help_overview:
    'Pick a reading font, code font, size, and line height. Disabling the package reverts every CSS custom property.',
  style_slot_typography: 'Chat typography custom properties',
  panel_settings: 'Chat Typography',
  'setting_font-family_label': 'Reading font family',
  'setting_font-family_system': 'System Sans',
  'setting_font-family_inter': 'Inter Variable',
  'setting_font-family_serif': 'Editorial Serif',
  'setting_font-family_rounded': 'Rounded Sans',
  'setting_mono-family_label': 'Code font family',
  'setting_mono-family_roboto': 'Roboto Mono',
  'setting_mono-family_jetbrains': 'JetBrains Mono',
  'setting_mono-family_ibm': 'IBM Plex Mono',
  'setting_mono-family_system': 'System Monospace',
  'setting_font-size-px_label': 'Message font size (px)',
  'setting_line-height_label': 'Line height',
  ui_preview_prose:
    'Readable conversations balance font size, rhythm, and contrast across long sessions.',
  ui_preview_code: 'const spacing = Math.round(size * lineHeight);',
  ui_tokens_heading: 'Emitted CSS tokens',
};

// Namespace `extCssSnippets`: package `rox.css-snippets`.
export default {
  card_name: 'CSS Token Snippets',
  card_summary:
    'Toggleable safe CSS custom-property snippets for chat radius, spacing density, borders, and code blocks.',
  card_description:
    'Lets you enable small reversible CSS token tweaks on the chat surface without raw stylesheets. Every value passes strict safety checks rejecting urls, imports, scripts, braces, semicolons, backslashes, and oversized inputs.',
  help_overview:
    'Toggle individual snippets or enter a safe radius override. Disabling restores previous token values.',
  style_slot_snippets: 'Chat surface CSS token snippets',
  panel_settings: 'CSS Token Snippets',
  'setting_rounded-bubbles_label': 'Rounded message bubbles',
  'setting_compact-density_label': 'Compact message density',
  'setting_framed-bubbles_label': 'Framed message borders',
  'setting_crisp-code-radius_label': 'Crisp code block corners',
  'setting_custom-radius_label': 'Custom bubble radius override',
  snippet_rounded_desc: 'Applies 18px corners instead of 10px on chat bubbles.',
  snippet_compact_desc: 'Reduces vertical gap between messages to 0.375rem.',
  snippet_framed_desc: 'Draws a 1px semantic edge border around bubbles.',
  snippet_code_desc: 'Tightens code block corner radius from 8px to 4px.',
  ui_custom_radius_placeholder: 'For example: 14px or 1rem',
  ui_tokens_heading: 'Emitted CSS tokens',
  error_unsafe_value:
    'Rejected unsafe CSS value. Use plain values up to 128 characters without url(), @import, expression(), javascript:, or braces.',
};

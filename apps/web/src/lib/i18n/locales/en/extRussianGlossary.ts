// Namespace `extRussianGlossary`: package `rox.russian-glossary`.
export default {
  card_name: 'Russian Explanations',
  card_summary:
    'Local Russian glossary for third-party extension commands and hints with original vs Russian comparison.',
  card_description:
    'Displays a local Russian explanation next to the original English wording for third-party extension descriptions, commands, and hints. Commands, flags, paths, and product names stay unchanged. Built-in Rox Russian does not depend on this extension, and no logs, fields, messages, or code are ever sent to any translator.',
  help_overview:
    'This extension declares zero network permissions. All glossary lookups stay local in your profile.',
  listing_first_run: 'Open Russian Glossary',
  panel_glossary: 'Russian Explanations',
  panel_settings: 'Russian Explanations',
  command_lookup: 'Look up Russian explanation',
  tool_glossary_lookup_title: 'Look up Russian glossary entry',
  setting_enabled_label: 'Show Russian explanations on third-party cards',
  'setting_show-original-first_label':
    'Show original text before Russian wording',
  setting_preserve_label: 'Extra names to keep unchanged',
  setting_preserve_help:
    'One identifier or brand name per line (max 2,000 characters).',
  ui_original_label: 'Original',
  ui_russian_label: 'Russian explanation',
  ui_no_translation: 'No local Russian explanation yet',
  ui_privacy_note:
    'Local glossary only: zero network access; logs, fields, messages, and code are excluded.',
  error_not_eligible:
    'Excluded source: logs, form fields, chat messages, and code are never translated.',
  error_fragment_lost:
    'The Russian wording dropped a protected command or name and was rejected.',
  error_entry_too_long: 'Glossary text is limited to 2,400 characters.',
  diag_disabled_by_setting:
    'Russian explanations are paused in extension settings.',
};

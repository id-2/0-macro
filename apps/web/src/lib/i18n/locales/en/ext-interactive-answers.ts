// Namespace `extInteractiveAnswers`: the package `rox.interactive-answers`.
// Loaded with the package; text the model reads stays in the manifest.
export default {
  // Catalog card title, at most 28 characters.
  card_name: 'Interactive answers',
  // Catalog card line, at most 90 characters.
  card_summary: 'Charts and questions with options inside agent replies.',
  card_description:
    'Agents answer with a chart or a question with options, drawn from a checked view. Your pick returns to the agent once. Every card has a text version, also when this extension is off.',
  help_text_version:
    'Open the text version under a card to read the same content without the card.',
  // Title of the agent tool in the tool list.
  tool_present_title: 'Show an interactive answer',
  perm_sessions_read_reason: 'Read the agent session that holds the card.',
  perm_sessions_write_reason: 'Send your picked answer back to the agent.',
  'setting_allow-charts_label': 'Allow charts',
  'setting_allow-charts_help':
    'When off, agents answer with text and tables instead of charts.',
  'setting_allow-choices_label': 'Allow questions with options',
  'setting_allow-choices_help':
    'When off, agents ask in text and you answer in your reply.',
  error_invalid_input: 'This card was rejected: its content is not valid.',
  error_policy_denied: 'This card type is off in the extension settings.',
  error_too_late: 'The agent no longer waits for this answer.',
  error_permission_revoked:
    'Answers cannot be sent: the extension lost the permission to write to sessions.',
};

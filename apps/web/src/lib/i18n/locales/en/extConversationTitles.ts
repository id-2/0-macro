// Namespace `extConversationTitles`: package `rox.ext.conversation-titles` (D20).
export default {
  card_name: 'Conversation-following titles',
  card_summary:
    'Refresh automatic titles on topic change while preserving manual titles.',
  card_description:
    'When the topic of a conversation changes, its automatic title is updated from your prompts using model.call and sessions.rename. An adequate title is kept word for word, and a manually edited title is never overwritten.',
  help_overview:
    'Disabling the extension keeps all current titles intact and leaves built-in first-message naming active. Use "Keep this title" to lock any title against automatic updates.',
  listing_first_run: 'Refresh conversation title now',
  command_refresh_title: 'Refresh title now',
  keyword_title: 'title',
  keyword_rename: 'rename',
  action_pin_title: 'Keep this title',
  panel_settings: 'Conversation-following titles',
  perm_sessions_read_reason:
    'Read your prompt messages to decide whether the title should update.',
  perm_sessions_write_reason:
    'Rename conversations whose title was generated automatically.',
  perm_model_call_reason:
    'Ask a fast model for a concise title when the topic changes.',
  'setting_target-words_label': 'Target title length (words)',
  'setting_target-words_help':
    'Target word count for non-CJK titles, from 1 to 20.',
  'setting_target-cjk-characters_label': 'Target title length (CJK characters)',
  'setting_target-cjk-characters_help':
    'Target character count for CJK titles, from 2 to 40.',
  'setting_max-input-bytes_label': 'Maximum prompt input (bytes)',
  'setting_max-input-bytes_help':
    'Conversations exceeding this JSON byte limit are skipped without truncation.',
  'setting_max-output-tokens_label': 'Maximum output tokens',
  'setting_max-output-tokens_help':
    'Token cap for the title model response, from 8 to 128.',
  'setting_timeout-ms_label': 'Model timeout (ms)',
  'setting_timeout-ms_help':
    'Maximum wait time for one title generation call, from 1000 to 60000 ms.',
  setting_scope_label: 'Where titles are refreshed',
  setting_scope_help:
    'Choose classic chats only or both classic chats and agent sessions.',
  setting_scope_classic: 'Classic AI chats only',
  setting_scope_all: 'Classic AI chats and agent sessions',
  'setting_min-prompts-before-retitle_label':
    'Minimum prompts before automatic refresh',
  'setting_min-prompts-before-retitle_help':
    'Number of user prompts required before automatic topic-change checks run.',
  ui_pinned_badge: 'Title pinned (manual)',
  ui_generated_badge: 'Title automatic',
  ui_title_updated: 'Updated title to "{{title}}"',
  ui_title_unchanged: 'Current title still matches the topic.',
  ui_title_pinned_toast: 'Title locked against automatic updates.',
  ui_diag_ok: 'Conversation-following titles is healthy.',
  error_title_pinned:
    'This title was edited manually and is never overwritten automatically.',
  error_input_too_large:
    'The prompts exceed the byte limit. The title is unchanged.',
  error_not_admitted: 'Automatic titles are paused: AI usage quota reached.',
  error_empty_title: 'The model returned an empty or invalid title.',
  error_permission_denied:
    'Required permissions (sessions.read, sessions.write, model.call) are missing.',
  error_invalid_settings:
    'Title generation settings are out of allowed bounds.',
};

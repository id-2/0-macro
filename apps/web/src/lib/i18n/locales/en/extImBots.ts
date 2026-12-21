// Namespace `extImBots`: package `rox.im-bots` (D25).
export default {
  card_name: 'Feishu/Lark and QQ bots',
  card_summary:
    'Connect messaging bots to Rox agents. Each chat gets its own session.',
  card_description:
    'Create any number of Feishu, Lark and QQ bots. Each bot has its own opaque secret reference, its own access rule and its own agent. Every chat of every bot has a separate history, and a repeated delivery never produces a second answer.',
  tool_im_reply_title: 'Send bot reply',
  adapter_platform_title: 'IM bot platform adapter',
  perm_external_connect_reason:
    'Keep a connection to the messaging platform for each bot.',
  perm_secret_store_reason:
    'Apply each bot secret through an opaque reference without reading its value.',
  perm_sessions_read_reason: 'Inspect sessions bound to each bot chat.',
  perm_sessions_start_reason:
    'Let the chosen agent handle incoming messages for each bot.',
  setting_dedup_hours_label: 'Event deduplication retention (hours)',
  setting_live_channels_label: 'Enable live Feishu/Lark and QQ channels',
  page_title: 'Bots',
  action_add: 'Add bot',
  action_check: 'Check setup',
  action_remove: 'Remove bot',
  field_platform: 'Platform',
  field_app_id: 'Application ID',
  field_secret: 'Application secret',
  field_access: 'Who can talk to the bot',
  field_access_owner: 'Only me',
  field_access_everyone: 'Everyone who can reach it',
  field_agent: 'Agent',
  state_running: 'Connected',
  state_stopped: 'Stopped',
  state_failed: 'Connection failed',
  state_simulator: 'Local simulator',
  error_conflict: 'A bot with this application ID already exists.',
  error_configuration: 'The bot settings are incomplete.',
  error_unavailable: 'This platform is not available.',
  error_live_disabled: 'Live channels are off. Only local simulators run.',
  error_uncertain:
    'The answer may not have been delivered. Check the chat before sending again.',
  error_permission: 'Sending is off for this bot.',
  help_sessions:
    'Each chat of each bot has its own session. Send /new in the chat to start over.',
};

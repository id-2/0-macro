// Namespace `extTencentDocs`: package `rox.connector.tencent-docs`.
export default {
  card_name: 'Tencent Docs',
  card_summary:
    'Read Tencent Docs documents and tables in Rox through the official MCP server.',
  card_description:
    'Connect your Tencent Docs account. The agent reads the documents and tables you can open. Editing stays off until you switch the access mode to read and write.',
  listing_first_run: 'Connect Tencent Docs',
  account_title: 'Tencent Docs account',
  tool_read_table_title: 'Read Tencent Docs table',
  tool_call_tool_title: 'Call Tencent Docs MCP tool',
  action_connect: 'Connect Tencent Docs',
  action_reconnect: 'Connect again',
  action_sign_out: 'Sign out',
  action_retry: 'Retry',
  action_cancel: 'Cancel',
  action_open: 'Open authorization page',
  status_connected: 'Connected',
  status_disconnected: 'Not connected',
  status_connecting: 'Connecting',
  status_reconnect: 'Reconnect',
  status_unavailable: 'Unavailable',
  mode_read_only: 'Read only',
  mode_read_write: 'Read and write',
  setting_access_mode_label: 'Access mode',
  setting_access_mode_help:
    'Read-only blocks all edit tools before any API call leaves Rox.',
  perm_network_reason:
    'Reach the official Tencent Docs MCP server at docs.qq.com.',
  perm_read_reason: 'Read documents and tables your account can open.',
  perm_connect_reason:
    'Sign in to Tencent Docs through your Rox MCP connection.',
  error_read_only:
    'Read-only mode is on. The edit was stopped before any request to Tencent Docs.',
  error_unknown_tool:
    'This tool is not classified as read-only, so read-only mode blocks it.',
  error_auth_incomplete: 'Authorization was not completed. Try again.',
  error_unavailable: 'Tencent Docs cannot be reached right now.',
  help_sign_out:
    'Sign out deletes the grant stored in Rox. Tencent Docs publishes no revocation endpoint, so remove the app in your Tencent Docs settings too.',
  help_browser: 'Finish authorization in a browser on this computer.',
};

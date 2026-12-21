// Namespace `extConnectorWecom`: package `rox.connector.wecom` (D27).
export default {
  card_name: 'WeCom directory',
  card_summary:
    'Find colleagues in the WeCom directory from Rox through wecom-cli.',
  card_description:
    "Connect the WeCom bot that wecom-cli uses on your computer. The agent searches the directory by name and shows the person's department and title. Rox does not install wecom-cli.",
  tool_run_title: 'Search WeCom directory',
  adapter_cli_title: 'wecom-cli provider adapter',
  setting_bin_dir_label: 'Folder with wecom-cli',
  setting_allow_changes_label: 'Allow changes',
  setting_timeout_label: 'Command time limit (ms)',
  help_no_revoke:
    'wecom-cli cannot revoke its authorization. Disconnecting blocks every command in Rox immediately. The CLI sign-in on the computer stays until you remove it yourself.',
  action_disconnect: 'Disconnect',
  action_change_bot: 'Change bot',
  account_title: 'WeCom account',
  status_connected: 'Connected',
  status_disconnected: 'Not connected',
  status_checking: 'Checking',
  status_unavailable: 'Unavailable',
  action_connect: 'Connect WeCom',
  action_sign_out: 'Sign out',
  action_retry: 'Retry',
  action_cancel: 'Cancel',
  action_open: 'Open authorization page',
  sign_out_body:
    'This also signs out the CLI in your own terminal on that computer.',
  perm_launch: 'Run the vendor CLI wecom-cli on the chosen computer.',
  perm_read: 'Read data your account can see.',
  perm_write: 'Change data after you allow it.',
  perm_connect: 'Connect and disconnect the WeCom account.',
  help_shared:
    'The CLI keeps one sign-in per computer. Rox and your terminal share it.',
  help_disable:
    'Turning the extension off removes its tool, guide and account section. Your Rox documents and sessions stay.',
  error_cli_missing:
    'wecom-cli is not installed on this computer. Rox does not install it. Install it yourself or set the folder in settings.',
  error_cli_not_executable:
    'wecom-cli was found but cannot be run. Check the file permissions.',
  error_platform: 'WeCom is not supported on this computer platform.',
  error_no_runtime: 'Choose a computer for this extension first.',
  error_signed_out: 'WeCom is not connected. Connect it on the extension page.',
  error_unverified: 'The WeCom sign-in could not be confirmed. Try again.',
  error_auth_denied:
    'Authorization was declined. Nothing was written and no new sign-in was started.',
  error_change_not_allowed:
    'This action changes data. Changes are not allowed for this extension.',
  error_command_failed: 'The command failed.',
  error_timeout: 'The command did not finish in time.',
  error_output_too_large: 'The command returned more than 1 MiB.',
  error_revoked: 'Access was revoked. The command was not run.',
};

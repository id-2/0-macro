// Namespace `extConnectorFeishu`: package `rox.connector.feishu` (D26).
export default {
  card_name: 'Feishu / Lark documents',
  card_summary: 'Read and edit Feishu documents from Rox through lark-cli.',
  card_description:
    'Connect the Feishu or Lark account that lark-cli already uses on your computer. The agent opens documents you can access and, after you allow changes, edits them. Rox does not install lark-cli.',
  tool_run_title: 'Run Feishu document action',
  adapter_cli_title: 'lark-cli provider adapter',
  setting_bin_dir_label: 'Folder with lark-cli',
  setting_allow_changes_label: 'Allow changes',
  setting_timeout_label: 'Command time limit (ms)',
  settings_link_app: 'Link app',
  error_no_app: 'No Feishu app is linked in lark-cli. Link an app first.',
  confirm_replace_app:
    'Linking another app replaces the current lark-cli configuration and its sign-ins.',
  account_title: 'Feishu account',
  status_connected: 'Connected',
  status_disconnected: 'Not connected',
  status_checking: 'Checking',
  status_unavailable: 'Unavailable',
  action_connect: 'Connect Feishu',
  action_sign_out: 'Sign out',
  action_retry: 'Retry',
  action_cancel: 'Cancel',
  action_open: 'Open authorization page',
  sign_out_body:
    'This also signs out the CLI in your own terminal on that computer.',
  perm_launch: 'Run the vendor CLI lark-cli on the chosen computer.',
  perm_read: 'Read data your account can see.',
  perm_write: 'Change data after you allow it.',
  perm_connect: 'Sign the account in and out.',
  help_shared:
    'The CLI keeps one sign-in per computer. Rox and your terminal share it.',
  help_disable:
    'Turning the extension off removes its tool, guide and account section. Your Rox documents and sessions stay.',
  error_cli_missing:
    'lark-cli is not installed on this computer. Rox does not install it. Install it yourself or set the folder in settings.',
  error_cli_not_executable:
    'lark-cli was found but cannot be run. Check the file permissions.',
  error_platform: 'Feishu is not supported on this computer platform.',
  error_no_runtime: 'Choose a computer for this extension first.',
  error_signed_out:
    'Feishu is not connected. Connect it on the extension page.',
  error_unverified: 'The Feishu sign-in could not be confirmed. Try again.',
  error_auth_denied:
    'Authorization was declined. Nothing was written and no new sign-in was started.',
  error_change_not_allowed:
    'This action changes data. Changes are not allowed for this extension.',
  error_command_failed: 'The command failed.',
  error_timeout: 'The command did not finish in time.',
  error_output_too_large: 'The command returned more than 1 MiB.',
  error_revoked: 'Access was revoked. The command was not run.',
};

// Namespace `extConnectorDingtalk`: package `rox.connector.dingtalk` (D28).
export default {
  card_name: 'DingTalk work data',
  card_summary: 'Read your DingTalk schedule from Rox through dws.',
  card_description:
    'Connect the DingTalk account that dws uses on your computer. The agent reads the schedule your account can see. A declined authorization stops the action: Rox does not retry and does not start a new sign-in. Rox does not install dws.',
  tool_run_title: 'Read DingTalk schedule',
  adapter_cli_title: 'dws provider adapter',
  setting_bin_dir_label: 'Folder with dws',
  setting_allow_changes_label: 'Allow changes',
  setting_timeout_label: 'Command time limit (ms)',
  help_admin:
    'Your organization administrator must allow CLI access in the DingTalk developer console.',
  detail_connected_as: 'Signed in as {{name}}, {{corp}}',
  account_title: 'DingTalk account',
  status_connected: 'Connected',
  status_disconnected: 'Not connected',
  status_checking: 'Checking',
  status_unavailable: 'Unavailable',
  action_connect: 'Connect DingTalk',
  action_sign_out: 'Sign out',
  action_retry: 'Retry',
  action_cancel: 'Cancel',
  action_open: 'Open authorization page',
  sign_out_body:
    'This also signs out the CLI in your own terminal on that computer.',
  perm_launch: 'Run the vendor CLI dws on the chosen computer.',
  perm_read: 'Read data your account can see.',
  perm_write: 'Change data after you allow it.',
  perm_connect: 'Sign the account in and out.',
  help_shared:
    'The CLI keeps one sign-in per computer. Rox and your terminal share it.',
  help_disable:
    'Turning the extension off removes its tool, guide and account section. Your Rox documents and sessions stay.',
  error_cli_missing:
    'dws is not installed on this computer. Rox does not install it. Install it yourself or set the folder in settings.',
  error_cli_not_executable:
    'dws was found but cannot be run. Check the file permissions.',
  error_platform: 'DingTalk is not supported on this computer platform.',
  error_no_runtime: 'Choose a computer for this extension first.',
  error_signed_out:
    'DingTalk is not connected. Connect it on the extension page.',
  error_unverified: 'The DingTalk sign-in could not be confirmed. Try again.',
  error_auth_denied:
    'Authorization was declined. Nothing was written and no new sign-in was started.',
  error_change_not_allowed:
    'This action changes data. Changes are not allowed for this extension.',
  error_command_failed: 'The command failed.',
  error_timeout: 'The command did not finish in time.',
  error_output_too_large: 'The command returned more than 1 MiB.',
  error_revoked: 'Access was revoked. The command was not run.',
};

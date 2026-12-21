// Namespace `extConnectorTencentMeeting`: package `rox.connector.tencent-meeting` (D30).
export default {
  card_name: 'Tencent Meeting',
  card_summary: 'See your Tencent Meeting schedule in Rox through tmeet.',
  card_description:
    "Connect the Tencent Meeting account that tmeet uses on your computer. The agent lists the day's meetings in your time zone. Changing a meeting needs your separate permission. Rox does not install tmeet.",
  tool_run_title: 'List or update Tencent Meeting schedule',
  adapter_cli_title: 'tmeet provider adapter',
  setting_bin_dir_label: 'Folder with tmeet',
  setting_allow_changes_label: 'Allow changes',
  setting_timeout_label: 'Command time limit (ms)',
  setting_time_zone_label: 'Time zone for meeting lists',
  detail_connected_as: 'Signed in as {{name}}',
  help_tz: 'Times are shown in the time zone of your Rox profile.',
  account_title: 'Tencent Meeting account',
  status_connected: 'Connected',
  status_disconnected: 'Not connected',
  status_checking: 'Checking',
  status_unavailable: 'Unavailable',
  action_connect: 'Connect Tencent Meeting',
  action_sign_out: 'Sign out',
  action_retry: 'Retry',
  action_cancel: 'Cancel',
  action_open: 'Open authorization page',
  sign_out_body:
    'This also signs out the CLI in your own terminal on that computer.',
  perm_launch: 'Run the vendor CLI tmeet on the chosen computer.',
  perm_read: 'Read data your account can see.',
  perm_write: 'Change data after you allow it.',
  perm_connect: 'Sign the account in and out.',
  help_shared:
    'The CLI keeps one sign-in per computer. Rox and your terminal share it.',
  help_disable:
    'Turning the extension off removes its tool, guide and account section. Your Rox documents and sessions stay.',
  error_cli_missing:
    'tmeet is not installed on this computer. Rox does not install it. Install it yourself or set the folder in settings.',
  error_cli_not_executable:
    'tmeet was found but cannot be run. Check the file permissions.',
  error_platform: 'Tencent Meeting is not supported on this computer platform.',
  error_no_runtime: 'Choose a computer for this extension first.',
  error_signed_out:
    'Tencent Meeting is not connected. Connect it on the extension page.',
  error_unverified:
    'The Tencent Meeting sign-in could not be confirmed. Try again.',
  error_auth_denied:
    'Authorization was declined. Nothing was written and no new sign-in was started.',
  error_change_not_allowed:
    'This action changes data. Changes are not allowed for this extension.',
  error_command_failed: 'The command failed.',
  error_timeout: 'The command did not finish in time.',
  error_output_too_large: 'The command returned more than 1 MiB.',
  error_revoked: 'Access was revoked. The command was not run.',
};

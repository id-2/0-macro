// Namespace `extEnvironmentModalSandbox`: package `rox.environment-modal-sandbox`.
export default {
  card_name: 'Modal sandbox environment',
  card_summary: 'Manage Modal cloud sandboxes and snapshots safely.',
  card_description:
    'Creates, starts, stops, snapshots, restores, and destroys Modal cloud sandboxes. Accepts only opaque secret_ref credential references; raw API keys and tokens are always rejected and never stored or echoed.',
  help_overview:
    'Configure an opaque secret_ref:<id> reference in Settings before launching a sandbox. Destroying a sandbox always asks for confirmation.',
  listing_task: 'Manage Modal cloud sandboxes',
  listing_example:
    'Create a Modal sandbox, capture a snapshot, restore it, or destroy it after confirmation.',
  listing_cap_lifecycle: 'Create, start, stop, and destroy sandboxes',
  listing_cap_snapshots: 'Capture and restore sandbox snapshots',
  listing_cap_secret_ref: 'Opaque secret_ref validation with raw-key rejection',
  listing_first_run: 'Open Modal sandbox panel',
  kw_modal: 'modal',
  kw_sandbox: 'sandbox',
  kw_cloud: 'cloud',
  panel_modal_sandbox: 'Modal sandboxes',
  adapter_modal_title: 'Modal cloud sandbox executor adapter',
  tool_create_title: 'Create Modal sandbox',
  tool_snapshot_title: 'Snapshot Modal sandbox',
  perm_sessions_read_reason:
    'Associate sandbox lifecycle records with the active agent session.',
  perm_network_connect_reason:
    'Reach api.modal.com for sandbox lifecycle operations.',
  perm_secrets_use_reason:
    'Authorize api.modal.com calls through an opaque secret_ref handled exclusively by the host.',
  setting_secret_ref_label: 'Modal secret reference',
  setting_secret_ref_help:
    'Opaque reference formatted as secret_ref:<id>. Raw tokens are rejected.',
  setting_image_label: 'Default image',
  setting_image_help: 'Default container image label for new sandboxes.',
  setting_idle_timeout_label: 'Idle timeout (seconds)',
  setting_idle_timeout_help:
    'Stop inactive sandboxes after this duration (60-3600 seconds).',
  placeholder_sandbox_label: 'Sandbox name',
  placeholder_secret_ref: 'secret_ref:modal-prod',
  aria_sandbox_label: 'New sandbox name',
  aria_panel: 'Modal sandbox panel',
  aria_tabs: 'Modal sandbox tabs',
  tab_sandboxes: 'Sandboxes',
  tab_config: 'Configuration',
  status_ref_configured: 'Reference set',
  status_ref_missing: 'No reference',
  status_ref_invalid: 'Invalid reference',
  status_creating: 'Creating',
  status_running: 'Running',
  status_stopped: 'Stopped',
  status_snapshotting: 'Snapshotting',
  status_destroyed: 'Destroyed',
  status_detached: 'Detached',
  action_create: 'Create',
  action_start: 'Start',
  action_stop: 'Stop',
  action_snapshot: 'Snapshot',
  action_restore: 'Restore',
  action_destroy: 'Destroy',
  action_cancel: 'Cancel',
  action_save_ref: 'Save reference',
  label_snapshots: 'Snapshots',
  value_idle_timeout: 'Idle timeout: {{seconds}}s',
  empty_sandboxes: 'No Modal sandboxes registered yet.',
  confirm_destroy_title: 'Destroy sandbox {{label}}?',
  confirm_destroy_body:
    'This permanently removes the sandbox and stops any running tasks inside it.',
  toast_raw_secret_rejected:
    'Raw API keys or tokens are rejected. Use secret_ref:<id>.',
  toast_secret_ref_saved: 'Opaque Modal secret reference saved.',
  toast_secret_ref_required:
    'Configure a valid secret_ref:<id> before creating a sandbox.',
  toast_action_queued: 'Sandbox action queued.',
  toast_sandbox_destroyed: 'Sandbox destroy confirmed.',
  diag_sessions_read_missing: 'Permission sessions.read is revoked.',
  diag_modal_permissions_missing:
    'Permissions network.connect and secrets.use are required for Modal calls.',
  diag_raw_secret_rejected:
    'Secret reference must match secret_ref:<id> without raw key material.',
};

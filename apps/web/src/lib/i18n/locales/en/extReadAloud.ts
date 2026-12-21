// Namespace `extReadAloud`: package `rox.read-aloud`.
export default {
  card_name: 'Read aloud',
  card_summary:
    'Listen to a single assistant reply and stop playback at any moment.',
  card_description:
    'Adds Read aloud and Stop reading controls for finished assistant replies. Only visible text from the single selected reply is sent to the synthesizer — neighboring messages, code blocks, tables, tool calls, reasoning, and hidden fields are never sent.',
  help_overview:
    'Device voices keep speech synthesis on your machine. Rox cloud voices require explicit permission.',
  listing_first_run: 'Stop current read-aloud playback',
  action_read: 'Read aloud',
  action_stop: 'Stop reading',
  panel_settings: 'Read aloud',
  tool_plan_title: 'Plan speech segments for one message',
  perm_messages_read_reason:
    'Read visible text of the single assistant reply you selected.',
  perm_connections_use_reason:
    'Synthesize speech using Rox cloud voices when enabled.',
  setting_synthesizer_label: 'Voice source',
  setting_voice_label: 'Voice',
  setting_segment_seconds_label: 'Target segment length (seconds)',
  synth_device: 'This device',
  synth_cloud: 'Rox cloud',
  error_permission: 'Reading is off. Allow access to the selected reply.',
  error_unavailable: 'No speech voice is available on this device.',
  error_synthesis: 'Speech synthesis failed. Click again to retry.',
  diag_missing_message_read:
    'Permission messages.read is not granted; read aloud cannot read replies.',
  ui_stopped: 'Read aloud stopped',
  ui_started: 'Reading reply aloud',
};

// Namespace `extVoiceInput`: package `rox.voice-input`.
export default {
  card_name: 'Voice input',
  card_summary:
    'Dictate into any draft using local recognition or consented Rox cloud transcription.',
  card_description:
    'Adds provider selection (local desktop recognizer or Rox cloud /dictation/transcribe), microphone picker, and audio-file transcription into your active draft. Without your permission, the microphone stays off and no audio leaves your device.',
  help_overview:
    'The provider is chosen before recording starts and never silently switches to cloud if local recognition fails.',
  listing_first_run: 'Transcribe an audio file into draft',
  panel_settings: 'Voice input',
  command_transcribe_file: 'Transcribe audio file into draft',
  action_dictate: 'Dictate into draft',
  adapter_local_recognizer: 'Local speech recognizer',
  perm_files_read_reason: 'Read a user-picked audio file for transcription.',
  perm_network_connect_reason:
    'Send audio to /dictation/transcribe only with your explicit cloud consent.',
  perm_connections_use_reason:
    'Use the consented Rox cloud dictation endpoint.',
  perm_profile_read_reason: 'Read profile voice-input preferences.',
  setting_provider_label: 'Recognition provider',
  setting_language_label: 'Language (ISO 639-1 or auto)',
  setting_device_label: 'Microphone device',
  setting_cloud_consent_label:
    'Allow uploading audio to Rox cloud (/dictation/transcribe)',
  setting_cloud_consent_help:
    'Off by default. Without consent, audio never leaves your device.',
  provider_auto: 'Automatic (local first)',
  provider_local: 'On this computer',
  provider_cloud: 'Rox cloud',
  error_permission_microphone: 'Microphone access is off. Allow it to dictate.',
  error_permission_upload:
    'Cloud audio upload is off. Grant consent or switch to local recognition.',
  error_recording_too_long: 'Recording exceeds the 299 second limit.',
  error_recording_too_large: 'Recording exceeds the 8 MiB limit.',
  error_model_missing: 'Local speech model is not prepared yet.',
  diag_no_provider_ready:
    'Neither local model nor consented cloud upload is enabled.',
  ui_transcript_inserted: 'Transcript inserted into draft',
};

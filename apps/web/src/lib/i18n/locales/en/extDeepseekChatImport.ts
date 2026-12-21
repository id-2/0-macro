// Namespace `extDeepseekChatImport`: package `rox.ext.deepseek-chat-import`.
export default {
  card_name: 'DeepSeek chat import',
  card_summary: 'Upload a DeepSeek export ZIP into a workspace you choose.',
  card_description:
    'Import the chats you exported from the DeepSeek website. Each conversation becomes a Rox chat with its original title, questions, reasoning, links, and answers. Importing the same archive again adds no duplicates.',
  help_overview: 'Disabling the extension keeps the imported chats.',
  listing_first_run: 'Import DeepSeek chats',
  command_open_import: 'Import DeepSeek chats',
  panel_import_title: 'Import DeepSeek chats',
  page_settings_title: 'DeepSeek chat import',
  tool_import_status_title: 'DeepSeek import status',
  perm_files_read_reason: 'Read the export ZIP archive you choose.',
  perm_documents_write_reason:
    'Create one chat for each imported conversation in the workspace you choose.',
  setting_max_sessions_label: 'Maximum conversations per import',
  setting_max_upload_bytes_label: 'Maximum archive size (bytes)',
  setting_max_entry_bytes_label: 'Maximum entry size (bytes)',
  setting_max_zip_entries_label: 'Maximum ZIP entries',
  setting_max_title_chars_label: 'Maximum chat title length',
  dialog_file: 'Export file',
  dialog_target: 'Workspace',
  dialog_import: 'Import',
  dialog_progress: 'Importing {{done}}/{{total}}',
  dialog_result:
    'Imported {{imported}}. Already imported: {{existing}}. Skipped: {{skipped}}.',
  error_too_large: 'The archive exceeds the size limit.',
  error_unsafe_path:
    'The archive contains a file path outside the archive. Nothing was imported.',
  error_unreadable_archive: 'The file is not a readable ZIP archive.',
  error_missing_manifest: 'The archive has no manifest.json.',
  error_missing_index: 'The archive has no chat_session_index.json.',
  error_unsupported_version: 'This export version is not supported.',
  error_no_conversations: 'The export lists no conversations.',
  error_target_not_found: 'The chosen workspace no longer exists.',
  error_busy: 'Another import is running.',
  error_cancelled: 'The import was cancelled.',
};

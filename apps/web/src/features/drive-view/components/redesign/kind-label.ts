import { type TranslationKey, t } from '@app/lib/i18n';
import type { DriveItemKind } from '../../core/drive-items';

const KIND_KEYS: Record<DriveItemKind, TranslationKey> = {
  folder: 'drive.kindFolder',
  project: 'drive.kindProject',
  markdown: 'drive.kindMarkdown',
  pdf: 'drive.kindPdf',
  image: 'drive.kindImage',
  video: 'drive.kindVideo',
  spreadsheet: 'drive.kindSpreadsheet',
  database: 'drive.kindDatabase',
  form: 'drive.kindForm',
  code: 'drive.kindCode',
  canvas: 'drive.kindCanvas',
  docx: 'drive.kindDocx',
  snippet: 'drive.kindSnippet',
  skill: 'drive.kindSkill',
  email: 'drive.kindEmail',
  chat: 'drive.kindChat',
  file: 'drive.kindFile',
};

export function driveKindLabel(kind: DriveItemKind): string {
  return t(KIND_KEYS[kind]);
}

/** Short badge on a card: the file's extension, or its kind when it has none. */
export function driveKindExtensionBadge(
  kind: DriveItemKind,
  fileType?: string
): string {
  if (fileType && fileType.length <= 6 && kind !== 'markdown') {
    return fileType.toUpperCase();
  }
  return driveKindLabel(kind);
}

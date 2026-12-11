// Pure helpers for rox.machine-files.
// Format and path helpers adapted from xMinor-1/bb-plugins (plugins/file-manager,
// commit 4944f5f9737f20aeccd8e2bb1e6742ca046a3775, MIT, Copyright (c) 2026 Foma).

import type { Host, ObjectRef } from '@macro-inc/extension-sdk';

export interface MachineFileRow {
  readonly name: string;
  readonly relativePath: string;
  readonly isDir: boolean;
  readonly size: number;
}

export interface MachineFilesState {
  readonly grantId: string | null;
  readonly currentDir: string;
  readonly entries: readonly MachineFileRow[];
  readonly selectedPath: string | null;
  readonly errorKey: string | null;
}

export const LAST_FOLDER_KEY = 'last-folder';

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return '0 B';
  if (bytes < 1024) return `${Math.round(bytes)} B`;
  const units = ['KB', 'MB', 'GB', 'TB'];
  let value = bytes / 1024;
  let idx = 0;
  while (value >= 1024 && idx < units.length - 1) {
    value /= 1024;
    idx += 1;
  }
  return `${value.toFixed(1)} ${units[idx]}`;
}

/** Validates a relative path client-side before sending it to the roxd files adapter. */
export function normalizeRelativePath(input: string): string | null {
  const trimmed = input.trim().replaceAll('\\', '/');
  if (trimmed === '' || trimmed === '.') return '';
  if (trimmed.startsWith('/') || trimmed.includes('\0')) return null;
  const parts = trimmed
    .split('/')
    .filter((segment) => segment !== '' && segment !== '.');
  if (parts.some((segment) => segment === '..')) return null;
  return parts.join('/');
}

export function validateEntryName(name: string): boolean {
  if (name === '' || name === '.' || name === '..') return false;
  if (name.includes('/') || name.includes('\\') || name.includes('\0'))
    return false;
  for (let i = 0; i < name.length; i += 1) {
    if (name.charCodeAt(i) < 0x20) return false;
  }
  return new TextEncoder().encode(name).length <= 255;
}

export async function saveLastFolder(
  host: Host,
  grantId: string,
  relDir: string
): Promise<void> {
  const safe = normalizeRelativePath(relDir);
  if (safe === null) {
    host.ui.toast('error_path_escape');
    return;
  }
  await host.storage.set(`${LAST_FOLDER_KEY}/${grantId}`, safe);
}

export async function loadLastFolder(
  host: Host,
  grantId: string
): Promise<string> {
  const saved = await host.storage.get<string>(`${LAST_FOLDER_KEY}/${grantId}`);
  if (saved === undefined) return '';
  return normalizeRelativePath(saved.value) ?? '';
}

export async function attachFileToSession(
  host: Host,
  fileRef: ObjectRef<'file'>,
  sessionId: string,
  turn: number
): Promise<boolean> {
  if (!host.permissions.has('sessions.write')) {
    host.ui.toast('error_permission_denied');
    return false;
  }
  await host.data.sessions.submit({
    sessionId,
    turn,
    cardId: `machine-file:${fileRef.id}`,
    value: {
      kind: 'machine-file-attachment',
      fileId: fileRef.id,
      name: fileRef.title,
    },
  });
  host.ui.toast('toast_attached_to_agent');
  return true;
}

export async function clearPackageData(host: Host): Promise<void> {
  const keys = await host.storage.list({ prefix: `${LAST_FOLDER_KEY}/` });
  for (const key of keys) {
    await host.storage.delete(key);
  }
}

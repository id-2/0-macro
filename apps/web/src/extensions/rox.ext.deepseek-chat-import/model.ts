// Model and client-side state helpers for `rox.ext.deepseek-chat-import` (D19).

import type { Host } from '@macro-inc/extension-sdk';
import {
  inspectZipCentralDirectory,
  type ZipGuardLimits,
} from './archive-guard';

export interface ImportRunResult {
  readonly workspaceId: string;
  readonly status: 'completed' | 'cancelled' | 'failed';
  readonly imported: number;
  readonly alreadyImported: number;
  readonly skipped: number;
}

export function readLimits(host: Host): ZipGuardLimits {
  return {
    maxUploadBytes: Number(
      host.settings.get('max-upload-bytes') ?? 536_870_912
    ),
    maxEntryBytes: Number(host.settings.get('max-entry-bytes') ?? 33_554_432),
    maxZipEntries: Number(host.settings.get('max-zip-entries') ?? 100_000),
  };
}

export function preflightArchive(host: Host, bytes: Uint8Array) {
  return inspectZipCentralDirectory(bytes, readLimits(host));
}

export async function loadLastRun(
  host: Host
): Promise<ImportRunResult | undefined> {
  const stored = await host.storage.get<ImportRunResult>('run/last');
  return stored?.value;
}

export async function diagnoseImport(
  host: Host
): Promise<{ code: string; messageKey: string }[]> {
  const findings: { code: string; messageKey: string }[] = [];
  if (!host.permissions.has('files.read')) {
    findings.push({
      code: 'missing_files_read',
      messageKey: 'perm_files_read_reason',
    });
  }
  const active = await host.storage.get<{ status?: string }>('run/active');
  if (active?.value?.status === 'running') {
    findings.push({ code: 'import_busy', messageKey: 'error_busy' });
  }
  return findings;
}

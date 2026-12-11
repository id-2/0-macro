// Local bundled glossary and profile-scoped user entry store for `rox.russian-glossary` (B17).
// Strictly local: zero network calls.

import type { Host } from '@macro-inc/extension-sdk';
import {
  isEligibleSourceKind,
  MAX_ENTRY_LENGTH,
  nameSet,
  normalize,
  POLICY_VERSION,
  parsePreserveSetting,
  preservesFragments,
  type SourceKind,
} from './policy';

export interface GlossaryEntry {
  readonly packageId: string;
  readonly stringKey: string;
  readonly original: string;
  readonly russian: string;
  readonly source: 'bundled' | 'user';
  readonly policyVersion: string;
}

export interface LookupResult {
  readonly status: 'translated' | 'no_translation';
  readonly original: string;
  readonly russian: string | null;
  readonly packageId?: string;
  readonly stringKey?: string;
  readonly source?: 'bundled' | 'user';
}

export type GlossaryErrorCode =
  | 'NOT_ELIGIBLE'
  | 'FRAGMENT_LOST'
  | 'ENTRY_TOO_LONG';

export class GlossaryError extends Error {
  constructor(
    readonly code: GlossaryErrorCode,
    message: string
  ) {
    super(message);
    this.name = 'GlossaryError';
  }
}

export const BUNDLED_GLOSSARY: readonly GlossaryEntry[] = [
  {
    packageId: 'thirdparty.sync-helper',
    stringKey: 'desc_sync',
    original: 'Run `rox sync --all` with GitHub.',
    russian: 'Запустите `rox sync --all` для синхронизации с GitHub.',
    source: 'bundled',
    policyVersion: POLICY_VERSION,
  },
  {
    packageId: 'thirdparty.git-tools',
    stringKey: 'cmd_rebase',
    original:
      'Rebase the current branch with `git rebase --onto` before opening a PR on GitHub.',
    russian:
      'Перебазируйте текущую ветку командой `git rebase --onto` перед открытием PR на GitHub.',
    source: 'bundled',
    policyVersion: POLICY_VERSION,
  },
  {
    packageId: 'thirdparty.mcp-bridge',
    stringKey: 'hint_mcp',
    original: 'Connect an MCP server over HTTPS using OAuth.',
    russian: 'Подключите сервер MCP по протоколу HTTPS с использованием OAuth.',
    source: 'bundled',
    policyVersion: POLICY_VERSION,
  },
];

export function userEntryKey(
  profileId: string,
  packageId: string,
  stringKey: string
): string {
  return `glossary/${profileId}/${packageId}/${stringKey}`;
}

export async function saveUserEntry(
  host: Host,
  params: {
    packageId: string;
    stringKey: string;
    original: string;
    russian: string;
    sourceKind: SourceKind;
  }
): Promise<GlossaryEntry> {
  if (!isEligibleSourceKind(params.sourceKind)) {
    throw new GlossaryError(
      'NOT_ELIGIBLE',
      `Source kind ${params.sourceKind} is excluded from glossary`
    );
  }
  const cleanOrig = normalize(params.original);
  const cleanRu = normalize(params.russian);
  if (
    cleanOrig.length > MAX_ENTRY_LENGTH ||
    cleanRu.length > MAX_ENTRY_LENGTH
  ) {
    throw new GlossaryError('ENTRY_TOO_LONG', 'Entry exceeds 2,400 characters');
  }
  const extra = parsePreserveSetting(
    host.settings.get<string>('preserve') ?? ''
  );
  const names = nameSet([params.packageId, ...extra]);
  if (!preservesFragments(cleanOrig, cleanRu, names)) {
    throw new GlossaryError(
      'FRAGMENT_LOST',
      'Russian wording dropped a protected command, path, or name'
    );
  }
  const entry: GlossaryEntry = {
    packageId: params.packageId,
    stringKey: params.stringKey,
    original: cleanOrig,
    russian: cleanRu,
    source: 'user',
    policyVersion: POLICY_VERSION,
  };
  await host.storage.set(
    userEntryKey(host.context.profileId, params.packageId, params.stringKey),
    entry
  );
  return entry;
}

export async function lookupGlossary(
  host: Host,
  params: {
    packageId?: string;
    stringKey?: string;
    sourceKind: SourceKind;
    originalText: string;
  }
): Promise<LookupResult> {
  if (!isEligibleSourceKind(params.sourceKind)) {
    throw new GlossaryError(
      'NOT_ELIGIBLE',
      `Source kind ${params.sourceKind} is excluded from glossary`
    );
  }
  const cleanOrig = normalize(params.originalText);
  if (cleanOrig.length > MAX_ENTRY_LENGTH) {
    throw new GlossaryError('ENTRY_TOO_LONG', 'Text exceeds 2,400 characters');
  }
  const extra = parsePreserveSetting(
    host.settings.get<string>('preserve') ?? ''
  );
  const names = nameSet([
    ...(params.packageId ? [params.packageId] : []),
    ...extra,
  ]);

  // 1. Check profile-scoped user entry first (must match current policyVersion and preserve fragments)
  if (params.packageId && params.stringKey) {
    const stored = await host.storage.get<GlossaryEntry>(
      userEntryKey(host.context.profileId, params.packageId, params.stringKey)
    );
    if (
      stored?.value &&
      stored.value.policyVersion === POLICY_VERSION &&
      stored.value.original === cleanOrig &&
      preservesFragments(cleanOrig, stored.value.russian, names)
    ) {
      return {
        status: 'translated',
        original: cleanOrig,
        russian: stored.value.russian,
        packageId: params.packageId,
        stringKey: params.stringKey,
        source: 'user',
      };
    }
  }

  // 2. Check bundled read-only dictionary
  const match = BUNDLED_GLOSSARY.find(
    (entry) =>
      (params.packageId && params.stringKey
        ? entry.packageId === params.packageId &&
          entry.stringKey === params.stringKey
        : entry.original === cleanOrig) &&
      preservesFragments(cleanOrig, entry.russian, names)
  );
  if (match) {
    return {
      status: 'translated',
      original: cleanOrig,
      russian: match.russian,
      packageId: match.packageId,
      stringKey: match.stringKey,
      source: 'bundled',
    };
  }

  return {
    status: 'no_translation',
    original: cleanOrig,
    russian: null,
    packageId: params.packageId,
    stringKey: params.stringKey,
  };
}

export async function listUserEntries(host: Host): Promise<GlossaryEntry[]> {
  const keys = await host.storage.list({
    prefix: `glossary/${host.context.profileId}/`,
  });
  const entries: GlossaryEntry[] = [];
  for (const key of keys) {
    const item = await host.storage.get<GlossaryEntry>(key);
    if (item?.value) entries.push(item.value);
  }
  return entries;
}

export async function deleteAllGlossaryData(host: Host): Promise<number> {
  const keys = await host.storage.list({ prefix: 'glossary/' });
  for (const key of keys) {
    await host.storage.delete(key);
  }
  return keys.length;
}

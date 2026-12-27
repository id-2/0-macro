// Pure data model and helpers for `rox.prompt-library`.

import type { ComposerSourceRow, Host } from '@rox-one/extension-sdk';

export const PROMPT_LIBRARY_STORAGE_KEY = 'prompt-library.v1';
export const MAX_PROMPT_ROWS = 20;
export const MAX_HISTORY_ITEMS = 50;

export type PromptEntryKind = 'template' | 'history';
export type PromptFilterTab = 'all' | 'starred' | 'history';

export interface PromptEntry {
  readonly id: string;
  readonly title: string;
  readonly command: string;
  readonly body: string;
  readonly tags: readonly string[];
  readonly starred: boolean;
  readonly kind: PromptEntryKind;
  readonly usedCount: number;
  readonly updatedAtMs: number;
}

export interface SubstitutionResult {
  readonly rendered: string;
  readonly variables: readonly string[];
  readonly unresolved: readonly string[];
}

export const DEFAULT_PROMPT_ENTRIES: readonly PromptEntry[] = [
  {
    id: 'tpl-review-diff',
    title: 'Review diff for regressions',
    command: 'review-diff',
    body: 'Review {{target}} for correctness, edge cases, and missing checks. Output concise findings grouped by severity.',
    tags: ['review', 'code'],
    starred: true,
    kind: 'template',
    usedCount: 1,
    updatedAtMs: 1_700_000_000_000,
  },
  {
    id: 'tpl-bug-repro',
    title: 'Reproduce and isolate bug',
    command: 'bug-repro',
    body: 'Investigate {{symptom}} in {{area}}. Identify root cause with evidence before changing code.',
    tags: ['debug'],
    starred: true,
    kind: 'template',
    usedCount: 1,
    updatedAtMs: 1_700_000_000_100,
  },
  {
    id: 'tpl-spec-brief',
    title: 'Draft implementation brief',
    command: 'spec-brief',
    body: 'Write a concise spec for {{feature}} covering goals, constraints, affected files, and verification steps.',
    tags: ['planning'],
    starred: false,
    kind: 'template',
    usedCount: 0,
    updatedAtMs: 1_700_000_000_200,
  },
];

const PLACEHOLDER_PATTERN = /\{\{\s*([a-zA-Z_][a-zA-Z0-9_-]{0,40})\s*\}\}/g;

export function extractVariables(body: string): string[] {
  const seen = new Set<string>();
  const result: string[] = [];
  for (const match of body.matchAll(PLACEHOLDER_PATTERN)) {
    const name = match[1];
    if (name && !seen.has(name)) {
      seen.add(name);
      result.push(name);
    }
  }
  return result;
}

export function substituteVariables(
  body: string,
  values: Readonly<Record<string, string>>
): SubstitutionResult {
  const variables = extractVariables(body);
  const unresolvedSet = new Set<string>();
  const rendered = body.replace(PLACEHOLDER_PATTERN, (full, rawName) => {
    const name = String(rawName);
    const replacement = values[name];
    if (typeof replacement === 'string' && replacement.trim().length > 0) {
      return replacement;
    }
    unresolvedSet.add(name);
    return full;
  });
  return {
    rendered,
    variables,
    unresolved: variables.filter((name) => unresolvedSet.has(name)),
  };
}

export function slugifyCommand(input: string): string {
  const slug = input
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 32);
  return slug || 'prompt';
}

export function filterPrompts(
  entries: readonly PromptEntry[],
  query: string,
  tab: PromptFilterTab
): PromptEntry[] {
  const normalized = query.trim().toLowerCase();
  return entries
    .filter((entry) => {
      if (tab === 'starred' && !entry.starred) return false;
      if (tab === 'history' && entry.kind !== 'history') return false;
      if (!normalized) return true;
      const haystack = [entry.title, entry.command, entry.body, ...entry.tags]
        .join(' ')
        .toLowerCase();
      return haystack.includes(normalized);
    })
    .sort((a, b) => {
      if (a.starred !== b.starred) return a.starred ? -1 : 1;
      return b.updatedAtMs - a.updatedAtMs;
    });
}

export function togglePromptStar(
  entries: readonly PromptEntry[],
  id: string
): PromptEntry[] {
  return entries.map((entry) =>
    entry.id === id ? { ...entry, starred: !entry.starred } : entry
  );
}

export function recordPromptUsage(
  entries: readonly PromptEntry[],
  id: string,
  nowMs: number
): PromptEntry[] {
  return entries.map((entry) =>
    entry.id === id
      ? { ...entry, usedCount: entry.usedCount + 1, updatedAtMs: nowMs }
      : entry
  );
}

export function addPromptTemplate(
  entries: readonly PromptEntry[],
  input: {
    readonly title: string;
    readonly body: string;
    readonly command?: string;
    readonly tags?: readonly string[];
    readonly starred?: boolean;
  },
  nowMs: number
): PromptEntry[] {
  const title = input.title.trim();
  const body = input.body.trim();
  if (!title || !body) return [...entries];
  const command = slugifyCommand(input.command?.trim() || title);
  const id = `tpl-${command}-${nowMs}`;
  const entry: PromptEntry = {
    id,
    title: title.slice(0, 120),
    command,
    body: body.slice(0, 2000),
    tags: (input.tags ?? [])
      .map((tag) => tag.trim().toLowerCase())
      .filter((tag) => tag.length > 0)
      .slice(0, 6),
    starred: input.starred ?? false,
    kind: 'template',
    usedCount: 0,
    updatedAtMs: nowMs,
  };
  return [entry, ...entries];
}

export function addHistoryPrompt(
  entries: readonly PromptEntry[],
  body: string,
  nowMs: number
): PromptEntry[] {
  const trimmed = body.trim();
  if (!trimmed) return [...entries];
  const existing = entries.find(
    (entry) => entry.kind === 'history' && entry.body === trimmed
  );
  if (existing) {
    return entries.map((entry) =>
      entry.id === existing.id
        ? { ...entry, usedCount: entry.usedCount + 1, updatedAtMs: nowMs }
        : entry
    );
  }
  const templates = entries.filter((entry) => entry.kind === 'template');
  const history = entries
    .filter((entry) => entry.kind === 'history')
    .sort((a, b) => b.updatedAtMs - a.updatedAtMs)
    .slice(0, MAX_HISTORY_ITEMS - 1);
  const next: PromptEntry = {
    id: `hist-${nowMs}-${history.length}`,
    title: trimmed.slice(0, 48),
    command: slugifyCommand(trimmed.slice(0, 24)),
    body: trimmed.slice(0, 2000),
    tags: [],
    starred: false,
    kind: 'history',
    usedCount: 1,
    updatedAtMs: nowMs,
  };
  return [...templates, next, ...history];
}

export function removePromptEntry(
  entries: readonly PromptEntry[],
  id: string
): PromptEntry[] {
  return entries.filter((entry) => entry.id !== id);
}

export function buildSlashRows(
  entries: readonly PromptEntry[],
  query: string
): ComposerSourceRow[] {
  const filtered = filterPrompts(entries, query, 'all').slice(
    0,
    MAX_PROMPT_ROWS
  );
  return filtered.map((entry) => ({
    id: entry.id,
    label: `/${entry.command} ${entry.title}`.slice(0, 200),
    detail: entry.body.slice(0, 140),
    insert: {
      kind: 'text',
      text: entry.body.slice(0, 2000),
    },
  }));
}

function isValidPromptEntry(value: unknown): value is PromptEntry {
  if (typeof value !== 'object' || value === null) return false;
  const record = value as Record<string, unknown>;
  return (
    typeof record.id === 'string' &&
    typeof record.title === 'string' &&
    typeof record.command === 'string' &&
    typeof record.body === 'string' &&
    Array.isArray(record.tags) &&
    typeof record.starred === 'boolean' &&
    (record.kind === 'template' || record.kind === 'history') &&
    typeof record.usedCount === 'number' &&
    typeof record.updatedAtMs === 'number'
  );
}

export async function loadPromptLibrary(host: Host): Promise<PromptEntry[]> {
  try {
    const stored = await host.storage.get<unknown>(PROMPT_LIBRARY_STORAGE_KEY);
    if (!stored || !Array.isArray(stored.value)) {
      return [...DEFAULT_PROMPT_ENTRIES];
    }
    const valid = stored.value.filter(isValidPromptEntry);
    return valid.length > 0 ? valid : [...DEFAULT_PROMPT_ENTRIES];
  } catch {
    return [...DEFAULT_PROMPT_ENTRIES];
  }
}

export async function savePromptLibrary(
  host: Host,
  entries: readonly PromptEntry[]
): Promise<void> {
  await host.storage.set(PROMPT_LIBRARY_STORAGE_KEY, [...entries]);
}

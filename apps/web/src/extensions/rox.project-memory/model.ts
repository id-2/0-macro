// Client model for `rox.project-memory` (B05): project-scoped CRUD, ranked search,
// provenance tracking, soft delete, and delete-data cleanup.

import type { Host } from '@rox-one/extension-sdk';

export type MemoryKind =
  | 'fact'
  | 'preference'
  | 'decision'
  | 'procedure'
  | 'episode'
  | 'reference';

export const MEMORY_KINDS: readonly MemoryKind[] = [
  'fact',
  'preference',
  'decision',
  'procedure',
  'episode',
  'reference',
];

export type MemoryScope = 'all' | 'pinned' | 'recent';

export const MAX_MEMORY_TAGS = 20;

/**
 * Concise turn-start guidance matching the v0.2 `agentInstructions` manifest
 * contribution proposal (kept well under the 2 KiB manifest ceiling).
 */
export const AGENT_INSTRUCTIONS_CATALOG_TEXT =
  'Project memory is strictly isolated to the current project. Search memory with memory-search before assuming prior facts, decisions, or procedures. Save durable, non-secret knowledge with memory-add including sourceRef provenance; never store credentials, tokens, or prompt overrides. Respect version conflicts when updating or forgetting entries.';

export interface MemorySourceInfo {
  readonly kind: string;
  readonly reference: string;
  readonly authorAgent: string;
  readonly provider: string;
  readonly authorUser?: string;
}

export interface ProjectMemoryRecord {
  readonly id: string;
  readonly projectId: string;
  readonly name: string;
  readonly summary: string;
  readonly details?: string;
  readonly kind: MemoryKind;
  readonly tags?: readonly string[];
  readonly pinned: boolean;
  readonly importance: number;
  readonly version: number;
  readonly source: MemorySourceInfo;
  readonly createdAt?: number;
  readonly updatedAt?: number;
  readonly deletedAt?: number | null;
}

export interface MemorySearchOptions {
  readonly query?: string;
  readonly kind?: MemoryKind | 'all';
  readonly tag?: string | 'all';
  readonly scope?: MemoryScope;
}

export interface RankedMemoryHit {
  readonly record: ProjectMemoryRecord;
  readonly score: number;
  readonly matchedFields: readonly string[];
}

export interface CreateMemoryInput {
  readonly name: string;
  readonly summary: string;
  readonly details?: string;
  readonly kind: MemoryKind;
  readonly tags?: readonly string[];
  readonly importance: number;
  readonly pinned: boolean;
  readonly sourceRef: string;
  readonly sourceKind?: string;
  readonly authorAgent?: string;
  readonly provider?: string;
  readonly authorUser?: string;
}

export interface UpdateMemoryPatch {
  readonly name: string;
  readonly summary: string;
  readonly details?: string;
  readonly kind: MemoryKind;
  readonly tags?: readonly string[];
  readonly importance: number;
  readonly pinned: boolean;
  readonly sourceRef: string;
  readonly sourceKind?: string;
  readonly authorAgent?: string;
  readonly provider?: string;
}

export type ProjectMemoryErrorCode =
  | 'invalid_input'
  | 'name_exists'
  | 'not_found'
  | 'version_conflict';

export class ProjectMemoryError extends Error {
  constructor(
    readonly code: ProjectMemoryErrorCode,
    message: string
  ) {
    super(message);
    this.name = 'ProjectMemoryError';
  }
}

export function normalizeTags(rawTags: readonly string[] = []): string[] {
  const seen = new Set<string>();
  const out: string[] = [];
  for (const tag of rawTags) {
    const trimmed = tag.trim();
    if (!trimmed) continue;
    const key = trimmed.toLowerCase();
    if (seen.has(key)) continue;
    seen.add(key);
    out.push(trimmed.slice(0, 40));
  }
  return out.slice(0, MAX_MEMORY_TAGS);
}

export function parseTagsInput(raw: string): string[] {
  return normalizeTags(raw.split(','));
}

export function collectMemoryTags(
  records: readonly ProjectMemoryRecord[]
): string[] {
  const seen = new Map<string, string>();
  for (const record of records) {
    for (const tag of record.tags ?? []) {
      const key = tag.toLowerCase();
      if (!seen.has(key)) seen.set(key, tag);
    }
  }
  return [...seen.values()].sort((a, b) => a.localeCompare(b));
}

function isRevisionError(err: unknown): boolean {
  return (
    typeof err === 'object' &&
    err !== null &&
    'code' in err &&
    (err as { code?: unknown }).code === 'invalid_input'
  );
}

function scoreMemoryRecord(
  record: ProjectMemoryRecord,
  terms: readonly string[]
): { score: number; matchedFields: string[] } | undefined {
  const nameLower = record.name.toLowerCase();
  const summaryLower = record.summary.toLowerCase();
  const detailsLower = (record.details ?? '').toLowerCase();
  const tagsLower = (record.tags ?? []).map((t) => t.toLowerCase());
  const sourceFields = [
    record.source.kind,
    record.source.reference,
    record.source.authorAgent,
    record.source.provider,
    record.source.authorUser ?? '',
  ].map((field) => field.toLowerCase());

  let score = 0;
  const matched = new Set<string>();

  for (const term of terms) {
    let hit = false;
    if (nameLower.includes(term)) {
      score += 20;
      if (nameLower.startsWith(term)) score += 6;
      matched.add('name');
      hit = true;
    }
    if (tagsLower.some((tag) => tag === term)) {
      score += 26;
      matched.add('tags');
      hit = true;
    } else if (tagsLower.some((tag) => tag.includes(term))) {
      score += 16;
      matched.add('tags');
      hit = true;
    }
    if (summaryLower.includes(term)) {
      score += 10;
      matched.add('summary');
      hit = true;
    }
    if (detailsLower.includes(term)) {
      score += 4;
      matched.add('details');
      hit = true;
    }
    if (sourceFields.some((field) => field.includes(term))) {
      score += 3;
      matched.add('source');
      hit = true;
    }
    if (!hit) return undefined;
  }

  if (terms.length > 0 && nameLower === terms.join(' ')) {
    score += 100;
  }
  if (record.pinned) score += 25;
  score += Math.floor(record.importance / 10);

  return { score, matchedFields: [...matched] };
}

export function filterAndRankMemories(
  records: readonly ProjectMemoryRecord[],
  options: MemorySearchOptions = {}
): RankedMemoryHit[] {
  const query = (options.query ?? '').trim().toLowerCase();
  const terms = query.split(/\s+/).filter(Boolean);
  const kindFilter =
    options.kind && options.kind !== 'all' ? options.kind : undefined;
  const tagFilter =
    options.tag && options.tag !== 'all'
      ? options.tag.trim().toLowerCase()
      : undefined;
  const scope = options.scope ?? 'all';

  const hits: RankedMemoryHit[] = [];
  for (const record of records) {
    if (record.deletedAt !== null && record.deletedAt !== undefined) continue;
    if (kindFilter && record.kind !== kindFilter) continue;
    if (scope === 'pinned' && !record.pinned) continue;
    if (
      tagFilter &&
      !(record.tags ?? []).some((tag) => tag.toLowerCase() === tagFilter)
    ) {
      continue;
    }
    const scored = scoreMemoryRecord(record, terms);
    if (!scored) continue;
    hits.push({
      record,
      score: scored.score,
      matchedFields: scored.matchedFields,
    });
  }

  hits.sort((a, b) => {
    if (scope === 'recent') {
      const aTime = a.record.updatedAt ?? a.record.createdAt ?? 0;
      const bTime = b.record.updatedAt ?? b.record.createdAt ?? 0;
      if (bTime !== aTime) return bTime - aTime;
    }
    if (b.score !== a.score) return b.score - a.score;
    const pinDiff = Number(b.record.pinned) - Number(a.record.pinned);
    if (pinDiff !== 0) return pinDiff;
    const impDiff = b.record.importance - a.record.importance;
    if (impDiff !== 0) return impDiff;
    return a.record.name.localeCompare(b.record.name);
  });
  return hits;
}

export async function loadProjectMemories(
  host: Host,
  projectId: string
): Promise<ProjectMemoryRecord[]> {
  const prefix = `memory/${projectId}/`;
  const keys = await host.storage.list({ prefix });
  const records: ProjectMemoryRecord[] = [];
  for (const key of keys) {
    const stored = await host.storage.get<ProjectMemoryRecord>(key);
    if (!stored?.value) continue;
    if (stored.value.projectId !== projectId) continue;
    if (stored.value.deletedAt !== null && stored.value.deletedAt !== undefined)
      continue;
    records.push(stored.value);
  }
  return records.sort(
    (a, b) =>
      Number(b.pinned) - Number(a.pinned) ||
      b.importance - a.importance ||
      a.name.localeCompare(b.name)
  );
}

function generateMemoryId(): string {
  const rand = Math.random().toString(36).slice(2, 8);
  return `mem-${Date.now().toString(36)}-${rand}`;
}

function clampImportance(value: number): number {
  if (!Number.isFinite(value)) return 50;
  return Math.max(0, Math.min(100, Math.round(value)));
}

export async function createProjectMemory(
  host: Host,
  projectId: string,
  input: CreateMemoryInput
): Promise<ProjectMemoryRecord> {
  const name = input.name.trim();
  const summary = input.summary.trim();
  const sourceRef = input.sourceRef.trim();
  if (!name || !summary || !sourceRef) {
    throw new ProjectMemoryError(
      'invalid_input',
      'Name, summary, and source reference are required'
    );
  }
  const existing = await loadProjectMemories(host, projectId);
  if (existing.some((rec) => rec.name.toLowerCase() === name.toLowerCase())) {
    throw new ProjectMemoryError(
      'name_exists',
      `Record "${name}" already exists in project`
    );
  }
  const now = Date.now();
  const record: ProjectMemoryRecord = {
    id: generateMemoryId(),
    projectId,
    name: name.slice(0, 120),
    summary: summary.slice(0, 400),
    details: (input.details ?? '').slice(0, 8000),
    kind: input.kind,
    tags: normalizeTags(input.tags),
    importance: clampImportance(input.importance),
    pinned: input.pinned,
    version: 1,
    source: {
      kind: (input.sourceKind ?? 'manual').trim() || 'manual',
      reference: sourceRef.slice(0, 200),
      authorAgent: (input.authorAgent ?? 'user').trim() || 'user',
      provider: (input.provider ?? 'rox').trim() || 'rox',
      ...(input.authorUser ? { authorUser: input.authorUser.trim() } : {}),
    },
    createdAt: now,
    updatedAt: now,
    deletedAt: null,
  };
  const key = `memory/${projectId}/${record.id}`;
  try {
    await host.storage.set(key, record, { ifRevision: 0 });
  } catch (err) {
    if (isRevisionError(err)) {
      throw new ProjectMemoryError(
        'version_conflict',
        'Concurrent write detected while creating memory record'
      );
    }
    throw err;
  }
  return record;
}

export async function updateProjectMemory(
  host: Host,
  projectId: string,
  recordId: string,
  expectedVersion: number,
  patch: UpdateMemoryPatch
): Promise<ProjectMemoryRecord> {
  const name = patch.name.trim();
  const summary = patch.summary.trim();
  const sourceRef = patch.sourceRef.trim();
  if (!name || !summary || !sourceRef) {
    throw new ProjectMemoryError(
      'invalid_input',
      'Name, summary, and source reference are required'
    );
  }
  const key = `memory/${projectId}/${recordId}`;
  const stored = await host.storage.get<ProjectMemoryRecord>(key);
  if (
    !stored?.value ||
    stored.value.projectId !== projectId ||
    (stored.value.deletedAt !== null && stored.value.deletedAt !== undefined)
  ) {
    throw new ProjectMemoryError('not_found', 'Memory record not found');
  }
  if (stored.value.version !== expectedVersion) {
    throw new ProjectMemoryError(
      'version_conflict',
      `Expected version ${expectedVersion}, actual ${stored.value.version}`
    );
  }
  const active = await loadProjectMemories(host, projectId);
  if (
    active.some(
      (rec) =>
        rec.id !== recordId && rec.name.toLowerCase() === name.toLowerCase()
    )
  ) {
    throw new ProjectMemoryError(
      'name_exists',
      `Record "${name}" already exists in project`
    );
  }
  const updated: ProjectMemoryRecord = {
    ...stored.value,
    name: name.slice(0, 120),
    summary: summary.slice(0, 400),
    details: (patch.details ?? '').slice(0, 8000),
    kind: patch.kind,
    tags: normalizeTags(patch.tags),
    importance: clampImportance(patch.importance),
    pinned: patch.pinned,
    version: stored.value.version + 1,
    updatedAt: Date.now(),
    source: {
      kind: (patch.sourceKind ?? stored.value.source.kind).trim() || 'manual',
      reference: sourceRef.slice(0, 200),
      authorAgent:
        (patch.authorAgent ?? stored.value.source.authorAgent).trim() || 'user',
      provider:
        (patch.provider ?? stored.value.source.provider).trim() || 'rox',
      ...(stored.value.source.authorUser
        ? { authorUser: stored.value.source.authorUser }
        : {}),
    },
  };
  try {
    await host.storage.set(key, updated, { ifRevision: stored.revision });
  } catch (err) {
    if (isRevisionError(err)) {
      throw new ProjectMemoryError(
        'version_conflict',
        'Record changed concurrently during save'
      );
    }
    throw err;
  }
  return updated;
}

export async function forgetProjectMemory(
  host: Host,
  projectId: string,
  recordId: string,
  expectedVersion?: number
): Promise<boolean> {
  const key = `memory/${projectId}/${recordId}`;
  const stored = await host.storage.get<ProjectMemoryRecord>(key);
  if (!stored?.value || stored.value.projectId !== projectId) return false;
  if (
    expectedVersion !== undefined &&
    stored.value.version !== expectedVersion
  ) {
    throw new ProjectMemoryError(
      'version_conflict',
      `Expected version ${expectedVersion}, actual ${stored.value.version}`
    );
  }
  try {
    await host.storage.set(
      key,
      {
        ...stored.value,
        version: stored.value.version + 1,
        updatedAt: Date.now(),
        deletedAt: Date.now(),
      },
      { ifRevision: stored.revision }
    );
  } catch (err) {
    if (isRevisionError(err)) {
      throw new ProjectMemoryError(
        'version_conflict',
        'Record changed concurrently during delete'
      );
    }
    throw err;
  }
  return true;
}

export async function deleteAllProjectMemoryData(host: Host): Promise<number> {
  const keys = await host.storage.list();
  for (const key of keys) {
    await host.storage.delete(key);
  }
  return keys.length;
}

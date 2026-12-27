// Clean-room implementation of `rox.specialists` (B16).
// Original code authored for Rox under AGPL-3.0-only.
// Zero upstream code, text, or assets from `tobi/bb-bots-sidebar`.

import type { Dispose, Host } from '@rox-one/extension-sdk';

export const MAX_INSTRUCTIONS_CHARS = 4096;
export const MAX_MEMORY_CHARS = 3000;
export const MAX_SETTINGS_JSON_CHARS = 16384;

/**
 * Concise turn-start guidance matching the v0.2 `agentInstructions` manifest
 * contribution proposal (kept well under the 2 KiB manifest ceiling).
 */
export const SPECIALIST_AGENT_INSTRUCTIONS_TEXT =
  'When a session is bound to a specialist, follow its role and system prompt strictly. Read and update only the bound specialist personal memory via specialist-read-state and specialist-update-state using expectedHash concurrency. Never read, infer, or leak state belonging to another specialist.';

export type ProjectLinkRole = 'owner' | 'member';

export interface SpecialistRecord {
  readonly id: string;
  readonly profileId: string;
  readonly name: string;
  readonly role: string;
  readonly instructions: string;
  readonly memory: string;
  readonly memoryHash: string;
  readonly settingsJson: string;
  readonly revision: number;
}

export interface ProjectLink {
  readonly specialistId: string;
  readonly projectId: string;
  readonly role: ProjectLinkRole;
}

export interface SessionBinding {
  readonly specialistId: string;
  readonly sessionId: string;
  readonly projectId?: string;
  readonly position: number;
  readonly completedAt?: string;
}

export interface SpecialistsCatalogState {
  readonly specialists: readonly SpecialistRecord[];
  readonly projectLinks: readonly ProjectLink[];
  readonly sessionBindings: readonly SessionBinding[];
}

export type SpecialistErrorCode =
  | 'PROJECT_ALREADY_OWNED'
  | 'STATE_CONFLICT'
  | 'MEMORY_FULL'
  | 'SETTINGS_INVALID_JSON'
  | 'SESSION_UNBOUND'
  | 'NOT_FOUND'
  | 'INVALID_INPUT';

export class SpecialistError extends Error {
  constructor(
    readonly code: SpecialistErrorCode,
    message: string
  ) {
    super(message);
    this.name = 'SpecialistError';
  }
}

const EMPTY_CATALOG: SpecialistsCatalogState = {
  specialists: [],
  projectLinks: [],
  sessionBindings: [],
};

const refreshListeners = new Set<(sessionId?: string) => void>();

export function subscribeSpecialistsRefresh(
  listener: (sessionId?: string) => void
): Dispose {
  refreshListeners.add(listener);
  return () => {
    refreshListeners.delete(listener);
  };
}

export function notifySpecialistsRefresh(sessionId?: string): void {
  for (const listener of refreshListeners) {
    listener(sessionId);
  }
}

export function clearSpecialistsRefreshListeners(): void {
  refreshListeners.clear();
}

export function refreshListenerCount(): number {
  return refreshListeners.size;
}

function isRevisionMismatch(err: unknown): boolean {
  return (
    typeof err === 'object' &&
    err !== null &&
    'code' in err &&
    (err as { code?: unknown }).code === 'invalid_input'
  );
}

/** Deterministic FNV-1a 64-bit hex digest for optimistic state concurrency (no Node crypto needed in browser). */
export function computeStateHash(memory: string, settingsJson: string): string {
  const input = `${memory}\u0000${settingsJson}`;
  let h1 = 0x811c9dc5;
  let h2 = 0x01000193;
  for (let i = 0; i < input.length; i += 1) {
    const c = input.charCodeAt(i);
    h1 = Math.imul(h1 ^ c, 0x01000193) >>> 0;
    h2 = Math.imul(h2 ^ (c + i), 0x85ebca6b) >>> 0;
  }
  return `${h1.toString(16).padStart(8, '0')}${h2.toString(16).padStart(8, '0')}`;
}

export function catalogKey(profileId: string): string {
  return `specialists/${profileId}`;
}

async function readCatalogEntry(host: Host): Promise<{
  state: SpecialistsCatalogState;
  revision: number;
}> {
  const entry = await host.storage.get<SpecialistsCatalogState>(
    catalogKey(host.context.profileId)
  );
  return {
    state: entry?.value ?? EMPTY_CATALOG,
    revision: entry?.revision ?? 0,
  };
}

export async function loadCatalog(
  host: Host
): Promise<SpecialistsCatalogState> {
  const { state } = await readCatalogEntry(host);
  return state;
}

export async function saveCatalog(
  host: Host,
  state: SpecialistsCatalogState,
  options?: { ifRevision?: number }
): Promise<SpecialistsCatalogState> {
  try {
    await host.storage.set(catalogKey(host.context.profileId), state, options);
  } catch (err) {
    if (isRevisionMismatch(err)) {
      throw new SpecialistError(
        'STATE_CONFLICT',
        'Specialists catalog changed concurrently'
      );
    }
    throw err;
  }
  return state;
}

function validateSettingsObject(raw: string): string {
  if (raw.length > MAX_SETTINGS_JSON_CHARS) {
    throw new SpecialistError(
      'SETTINGS_INVALID_JSON',
      'Settings JSON exceeds 16,384 characters'
    );
  }
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch {
    throw new SpecialistError('SETTINGS_INVALID_JSON', 'Invalid JSON syntax');
  }
  if (parsed === null || typeof parsed !== 'object' || Array.isArray(parsed)) {
    throw new SpecialistError(
      'SETTINGS_INVALID_JSON',
      'Settings must be a JSON object'
    );
  }
  return raw;
}

export async function createSpecialist(
  host: Host,
  params: {
    id: string;
    name: string;
    role: string;
    instructions: string;
    memory?: string;
    settingsJson?: string;
  }
): Promise<SpecialistRecord> {
  const name = params.name.trim();
  const role = params.role.trim();
  const id = params.id.trim();
  if (!id || !name || !role) {
    throw new SpecialistError('INVALID_INPUT', 'Id, name, and role required');
  }
  if (params.instructions.length > MAX_INSTRUCTIONS_CHARS) {
    throw new SpecialistError(
      'INVALID_INPUT',
      'Instructions exceed 4,096 characters'
    );
  }
  const memory = params.memory ?? '';
  if (memory.length > MAX_MEMORY_CHARS) {
    throw new SpecialistError('MEMORY_FULL', 'Memory exceeds 3,000 characters');
  }
  const settingsJson = validateSettingsObject(params.settingsJson ?? '{}');
  const { state: catalog, revision } = await readCatalogEntry(host);
  if (catalog.specialists.some((s) => s.id === id)) {
    throw new SpecialistError(
      'STATE_CONFLICT',
      `Specialist ${id} already exists`
    );
  }
  const record: SpecialistRecord = {
    id,
    profileId: host.context.profileId,
    name,
    role,
    instructions: params.instructions,
    memory,
    memoryHash: computeStateHash(memory, settingsJson),
    settingsJson,
    revision: 1,
  };
  await saveCatalog(
    host,
    {
      ...catalog,
      specialists: [...catalog.specialists, record],
    },
    { ifRevision: revision }
  );
  notifySpecialistsRefresh();
  return record;
}

export async function updateSpecialist(
  host: Host,
  specialistId: string,
  patch: {
    name?: string;
    role?: string;
    instructions?: string;
    memory?: string;
    settingsJson?: string;
    expectedRevision?: number;
  }
): Promise<SpecialistRecord> {
  const { state: catalog, revision } = await readCatalogEntry(host);
  const idx = catalog.specialists.findIndex((s) => s.id === specialistId);
  if (idx < 0) {
    throw new SpecialistError(
      'NOT_FOUND',
      `Specialist ${specialistId} not found`
    );
  }
  const current = catalog.specialists[idx]!;
  if (
    patch.expectedRevision !== undefined &&
    current.revision !== patch.expectedRevision
  ) {
    throw new SpecialistError(
      'STATE_CONFLICT',
      `Expected revision ${patch.expectedRevision}, actual ${current.revision}`
    );
  }
  const nextName = patch.name !== undefined ? patch.name.trim() : current.name;
  const nextRole = patch.role !== undefined ? patch.role.trim() : current.role;
  if (!nextName || !nextRole) {
    throw new SpecialistError('INVALID_INPUT', 'Name and role are required');
  }
  const nextInstructions =
    patch.instructions !== undefined
      ? patch.instructions
      : current.instructions;
  if (nextInstructions.length > MAX_INSTRUCTIONS_CHARS) {
    throw new SpecialistError(
      'INVALID_INPUT',
      'Instructions exceed 4,096 characters'
    );
  }
  const nextMemory = patch.memory !== undefined ? patch.memory : current.memory;
  if (nextMemory.length > MAX_MEMORY_CHARS) {
    throw new SpecialistError('MEMORY_FULL', 'Memory exceeds 3,000 characters');
  }
  const nextSettings =
    patch.settingsJson !== undefined
      ? validateSettingsObject(patch.settingsJson)
      : current.settingsJson;

  const updated: SpecialistRecord = {
    ...current,
    name: nextName,
    role: nextRole,
    instructions: nextInstructions,
    memory: nextMemory,
    settingsJson: nextSettings,
    memoryHash: computeStateHash(nextMemory, nextSettings),
    revision: current.revision + 1,
  };
  await saveCatalog(
    host,
    {
      ...catalog,
      specialists: catalog.specialists.map((item, i) =>
        i === idx ? updated : item
      ),
    },
    { ifRevision: revision }
  );
  notifySpecialistsRefresh();
  return updated;
}

export async function deleteSpecialist(
  host: Host,
  specialistId: string
): Promise<boolean> {
  const { state: catalog, revision } = await readCatalogEntry(host);
  const nextSpecialists = catalog.specialists.filter(
    (item) => item.id !== specialistId
  );
  if (nextSpecialists.length === catalog.specialists.length) return false;
  await saveCatalog(
    host,
    {
      specialists: nextSpecialists,
      projectLinks: catalog.projectLinks.filter(
        (link) => link.specialistId !== specialistId
      ),
      sessionBindings: catalog.sessionBindings.filter(
        (binding) => binding.specialistId !== specialistId
      ),
    },
    { ifRevision: revision }
  );
  notifySpecialistsRefresh();
  return true;
}

export async function linkProject(
  host: Host,
  specialistId: string,
  projectId: string,
  role: ProjectLinkRole
): Promise<ProjectLink> {
  const trimmedProject = projectId.trim();
  if (!trimmedProject) {
    throw new SpecialistError('INVALID_INPUT', 'Project id is required');
  }
  const { state: catalog, revision } = await readCatalogEntry(host);
  if (!catalog.specialists.some((s) => s.id === specialistId)) {
    throw new SpecialistError(
      'NOT_FOUND',
      `Specialist ${specialistId} not found`
    );
  }
  if (role === 'owner') {
    const existingOwner = catalog.projectLinks.find(
      (l) =>
        l.projectId === trimmedProject &&
        l.role === 'owner' &&
        l.specialistId !== specialistId
    );
    if (existingOwner) {
      throw new SpecialistError(
        'PROJECT_ALREADY_OWNED',
        `Project ${trimmedProject} is already owned by ${existingOwner.specialistId}`
      );
    }
  }
  const filtered = catalog.projectLinks.filter(
    (l) => !(l.specialistId === specialistId && l.projectId === trimmedProject)
  );
  const link: ProjectLink = { specialistId, projectId: trimmedProject, role };
  await saveCatalog(
    host,
    { ...catalog, projectLinks: [...filtered, link] },
    { ifRevision: revision }
  );
  notifySpecialistsRefresh();
  return link;
}

export async function bindSession(
  host: Host,
  specialistId: string,
  sessionId: string,
  projectId?: string
): Promise<SessionBinding> {
  const { state: catalog, revision } = await readCatalogEntry(host);
  if (!catalog.specialists.some((s) => s.id === specialistId)) {
    throw new SpecialistError(
      'NOT_FOUND',
      `Specialist ${specialistId} not found`
    );
  }
  const others = catalog.sessionBindings.filter(
    (b) => b.sessionId !== sessionId
  );
  const nextPosition = others.filter(
    (b) => b.specialistId === specialistId
  ).length;
  const binding: SessionBinding = {
    specialistId,
    sessionId,
    projectId,
    position: nextPosition,
  };
  await saveCatalog(
    host,
    {
      ...catalog,
      sessionBindings: [...others, binding],
    },
    { ifRevision: revision }
  );
  notifySpecialistsRefresh(sessionId);
  return binding;
}

export function getActiveSpecialistForSession(
  catalog: SpecialistsCatalogState,
  sessionId: string
): SpecialistRecord | undefined {
  const binding = catalog.sessionBindings.find(
    (b) => b.sessionId === sessionId
  );
  if (!binding) return undefined;
  return catalog.specialists.find((s) => s.id === binding.specialistId);
}

export function listSpecialistSessions(
  catalog: SpecialistsCatalogState,
  specialistId: string
): SessionBinding[] {
  return catalog.sessionBindings
    .filter((b) => b.specialistId === specialistId)
    .sort((a, b) => a.position - b.position);
}

export function listSpecialistProjects(
  catalog: SpecialistsCatalogState,
  specialistId: string
): ProjectLink[] {
  return catalog.projectLinks.filter((l) => l.specialistId === specialistId);
}

/**
 * Host-scoped read tool: identity is resolved EXCLUSIVELY from `callerSessionId`.
 * Any untrusted `specialistId` supplied in tool arguments is ignored.
 */
export async function readBoundSpecialistState(
  host: Host,
  callerSessionId: string,
  _ignoredArgs?: { specialistId?: string; includeSettings?: boolean }
): Promise<{
  specialistId: string;
  name: string;
  role: string;
  instructions: string;
  memory: string;
  memoryHash: string;
  settingsJson?: string;
  projects: readonly ProjectLink[];
}> {
  const catalog = await loadCatalog(host);
  const binding = catalog.sessionBindings.find(
    (b) => b.sessionId === callerSessionId
  );
  if (!binding) {
    throw new SpecialistError(
      'SESSION_UNBOUND',
      'Calling session is not bound to a specialist'
    );
  }
  const specialist = catalog.specialists.find(
    (s) => s.id === binding.specialistId
  );
  if (!specialist) {
    throw new SpecialistError('NOT_FOUND', 'Bound specialist missing');
  }
  return {
    specialistId: specialist.id,
    name: specialist.name,
    role: specialist.role,
    instructions: specialist.instructions,
    memory: specialist.memory,
    memoryHash: specialist.memoryHash,
    ...(_ignoredArgs?.includeSettings
      ? { settingsJson: specialist.settingsJson }
      : {}),
    projects: listSpecialistProjects(catalog, specialist.id),
  };
}

/**
 * Host-scoped update tool: mutates ONLY the specialist bound to `callerSessionId`.
 * Checks optimistic `expectedHash` before writing; enforces 3,000-char memory cap.
 */
export async function updateBoundSpecialistState(
  host: Host,
  callerSessionId: string,
  args: {
    specialistId?: string;
    appendMemory?: string;
    replaceMemory?: string;
    expectedHash?: string;
    settingsJson?: string;
  }
): Promise<SpecialistRecord> {
  const { state: catalog, revision } = await readCatalogEntry(host);
  const binding = catalog.sessionBindings.find(
    (b) => b.sessionId === callerSessionId
  );
  if (!binding) {
    throw new SpecialistError(
      'SESSION_UNBOUND',
      'Calling session is not bound to a specialist'
    );
  }
  const idx = catalog.specialists.findIndex(
    (s) => s.id === binding.specialistId
  );
  if (idx < 0) {
    throw new SpecialistError('NOT_FOUND', 'Bound specialist missing');
  }
  const current = catalog.specialists[idx]!;
  if (
    args.expectedHash !== undefined &&
    args.expectedHash !== current.memoryHash
  ) {
    throw new SpecialistError(
      'STATE_CONFLICT',
      'Stale expectedHash: specialist state changed concurrently'
    );
  }

  let nextMemory = current.memory;
  if (args.replaceMemory !== undefined) {
    nextMemory = args.replaceMemory;
  } else if (args.appendMemory !== undefined) {
    nextMemory = current.memory
      ? `${current.memory}\n${args.appendMemory}`
      : args.appendMemory;
  }
  if (nextMemory.length > MAX_MEMORY_CHARS) {
    throw new SpecialistError('MEMORY_FULL', 'Memory exceeds 3,000 characters');
  }

  const nextSettings =
    args.settingsJson !== undefined
      ? validateSettingsObject(args.settingsJson)
      : current.settingsJson;

  const updated: SpecialistRecord = {
    ...current,
    memory: nextMemory,
    settingsJson: nextSettings,
    memoryHash: computeStateHash(nextMemory, nextSettings),
    revision: current.revision + 1,
  };
  const nextList = catalog.specialists.map((s, i) => (i === idx ? updated : s));
  await saveCatalog(
    host,
    { ...catalog, specialists: nextList },
    { ifRevision: revision }
  );
  notifySpecialistsRefresh(callerSessionId);
  return updated;
}

/** Builds isolated prompt contribution for a session (returns null when unbound). */
export function buildPromptContribution(
  catalog: SpecialistsCatalogState,
  sessionId: string
): string | null {
  const specialist = getActiveSpecialistForSession(catalog, sessionId);
  if (!specialist) return null;
  const sections = [
    `Specialist: ${specialist.name} (${specialist.role})`,
    specialist.instructions ? `Instructions:\n${specialist.instructions}` : '',
    specialist.memory ? `Personal Memory:\n${specialist.memory}` : '',
  ].filter(Boolean);
  return sections.join('\n\n').slice(0, MAX_INSTRUCTIONS_CHARS);
}

export async function deleteAllSpecialistsData(host: Host): Promise<number> {
  const keys = await host.storage.list({ prefix: 'specialists/' });
  for (const key of keys) {
    await host.storage.delete(key);
  }
  return keys.length;
}

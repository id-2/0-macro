/**
 * Delegation: one task, one preset, one agent run.
 *
 * The seed prompt layout and the status-advance rule are adapted from
 * get-bb/bb plugins/tasks/delegate/index.ts:100-135 and :340-348 (MIT,
 * Copyright (c) 2026 Michael Yong).
 *
 * The agent is NOT set as the task assignee: crates/agent_trigger starts its
 * own session on assignment (task_assignment.rs:71-86), which would make two
 * runs. The session links to the task through `agent_session.task_id`.
 */
import type { Host, ObjectRef, SessionSnapshot } from '@rox-one/extension-sdk';
import { ExtensionHostError, teamTasksHost } from './host-ports';

export type DelegationPreset = {
  name: string;
  agentId: string;
  instructions?: string;
};

export const PRESETS_KEY = 'delegation-presets';
export const PRESETS_STORAGE_KEY = 'presets/delegation';
export const ADVANCE_KEY = 'advance-status-on-delegate';
export const MAX_PRESETS = 20;
export const MAX_PRESET_NAME_LENGTH = 60;
export const MAX_PRESET_INSTRUCTIONS_LENGTH = 4000;

/** Statuses that advance to `in progress` on delegation (upstream rule). */
const ADVANCING = new Set(['backlog', 'todo', 'not started']);
const IN_PROGRESS = 'in progress';

function isValidPreset(value: unknown): value is DelegationPreset {
  if (typeof value !== 'object' || value === null) return false;
  const candidate = value as Record<string, unknown>;
  return (
    typeof candidate.name === 'string' &&
    candidate.name.trim().length > 0 &&
    typeof candidate.agentId === 'string' &&
    candidate.agentId.trim().length > 0
  );
}

export function normalizePresets(raw: unknown): DelegationPreset[] {
  if (!Array.isArray(raw)) return [];
  const result: DelegationPreset[] = [];
  for (const item of raw) {
    if (!isValidPreset(item)) continue;
    const instructions =
      typeof item.instructions === 'string' &&
      item.instructions.trim().length > 0
        ? item.instructions.trim().slice(0, MAX_PRESET_INSTRUCTIONS_LENGTH)
        : undefined;
    result.push({
      name: item.name.trim().slice(0, MAX_PRESET_NAME_LENGTH),
      agentId: item.agentId.trim(),
      ...(instructions ? { instructions } : {}),
    });
    if (result.length >= MAX_PRESETS) break;
  }
  return result;
}

export function presetsOf(host: Host): DelegationPreset[] {
  const value = host.settings.get<DelegationPreset[]>(PRESETS_KEY);
  return normalizePresets(value);
}

export async function loadStoredPresets(
  host: Host
): Promise<DelegationPreset[] | undefined> {
  try {
    const entry =
      await host.storage.get<DelegationPreset[]>(PRESETS_STORAGE_KEY);
    if (!entry) return undefined;
    return normalizePresets(entry.value);
  } catch {
    return undefined;
  }
}

export async function saveStoredPresets(
  host: Host,
  presets: readonly DelegationPreset[]
): Promise<DelegationPreset[]> {
  const normalized = normalizePresets(presets);
  await host.storage.set(PRESETS_STORAGE_KEY, normalized);
  try {
    await host.settings.set(PRESETS_KEY, normalized);
  } catch {
    // Package storage remains the source of truth when settings are read-only.
  }
  return normalized;
}

export async function resolvePresets(host: Host): Promise<DelegationPreset[]> {
  const stored = await loadStoredPresets(host);
  if (stored !== undefined) return stored;
  return presetsOf(host);
}

export function buildSeedPrompt(
  task: ObjectRef<'task'>,
  preset: DelegationPreset
): string {
  const sections = [
    `# Task: ${task.title}`,
    `Task id: ${task.id}`,
    'Work on this task. Report the result in your final message.',
  ];
  if (preset.instructions?.trim())
    sections.push('## Instructions', preset.instructions.trim());
  return sections.join('\n\n');
}

/**
 * Starts at most one run for (task, preset, key). The idempotency key makes a
 * repeated click, command or event delivery return the same session.
 */
export async function delegate(
  host: Host,
  task: ObjectRef<'task'>,
  presetName: string,
  key: string
): Promise<SessionSnapshot> {
  const presets = await resolvePresets(host);
  const preset = presets.find((p) => p.name === presetName);
  if (!preset) throw new ExtensionHostError('preset_not_found');
  const current = await host.data.tasks.get(task.id);
  const session = await host.data.sessions.start({
    agentId: preset.agentId,
    taskId: task.id,
    instructions: buildSeedPrompt(task, preset),
    idempotencyKey: `rox.team-tasks:delegate:${task.id}:${preset.name}:${key}`,
  });
  // `sessions.start` with `taskId` must write agent_session.task_id; the
  // explicit link below repeats it so an older host still links the run.
  if (session.taskId !== task.id) {
    await teamTasksHost(host).sessions.setTask({
      sessionId: session.ref.id,
      taskId: task.id,
    });
  }
  if (
    host.settings.get<boolean>(ADVANCE_KEY) !== false &&
    ADVANCING.has(current.status.toLowerCase())
  ) {
    await host.data.tasks.update(task.id, { status: IN_PROGRESS });
  }
  return session;
}

/** The newest session linked to the task, or undefined. */
export async function latestRun(
  host: Host,
  taskId: string
): Promise<SessionSnapshot | undefined> {
  const runs = await host.data.sessions.list({ taskId, limit: 20 });
  return runs[0];
}

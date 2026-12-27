// Session log grouping, failure locator, per-turn statistics, and access check
// for `rox.agent-session-inspector` (dossier D13).

import type { Host } from '@rox-one/extension-sdk';
import { redactString, sanitizePayload } from './redact';

export interface RawSessionEvent {
  readonly eventId: string;
  readonly turn: number;
  readonly step: number;
  readonly type: string;
  readonly at: string;
  readonly toolName?: string;
  readonly status?: 'ok' | 'running' | 'failed' | 'cancelled';
  readonly summary?: string;
  readonly error?: string;
  readonly durationMs?: number;
  readonly modelTimeMs?: number;
  readonly toolTimeMs?: number;
  readonly firstTokenMs?: number;
  readonly inputTokens?: number;
  readonly outputTokens?: number;
  readonly cachedTokens?: number;
  /** Any extra properties (e.g. rawInput, headers, _meta) are stripped before reaching UI/export. */
  readonly [key: string]: unknown;
}

export interface InspectorEventRow {
  readonly eventId: string;
  readonly turn: number;
  readonly step: number;
  readonly type: string;
  readonly at: string;
  readonly toolName: string | null;
  readonly status: 'ok' | 'running' | 'failed' | 'cancelled';
  readonly summary: string;
  readonly error: string | null;
  readonly durationMs: number;
  readonly redactionCount: number;
}

export interface StepGroup {
  readonly step: number;
  readonly events: readonly InspectorEventRow[];
  readonly hasError: boolean;
}

export interface TurnGroup {
  readonly turn: number;
  readonly steps: readonly StepGroup[];
  readonly eventCount: number;
  readonly errorCount: number;
}

export interface TurnStatisticsRow {
  readonly turn: number;
  readonly stepCount: number;
  readonly eventCount: number;
  readonly toolCalls: number;
  readonly errors: number;
  readonly inputTokens: number;
  readonly outputTokens: number;
  readonly cachedTokens: number;
  readonly cacheHitRatio: number;
  readonly firstTokenMs: number | null;
  readonly modelTimeMs: number;
  readonly toolTimeMs: number;
}

export interface SessionStatistics {
  readonly turns: readonly TurnStatisticsRow[];
  readonly totalEvents: number;
  readonly totalErrors: number;
  readonly totalInputTokens: number;
  readonly totalOutputTokens: number;
  readonly totalModelTimeMs: number;
  readonly totalToolTimeMs: number;
}

export interface FailureLocation {
  readonly event: InspectorEventRow;
  readonly turn: number;
  readonly step: number;
  readonly error: string;
}

export interface SessionInspection {
  readonly sessionId: string;
  readonly events: readonly InspectorEventRow[];
  readonly turns: readonly TurnGroup[];
  readonly statistics: SessionStatistics;
  readonly totalRedactions: number;
}

export type AccessResult<T> =
  | { readonly ok: true; readonly data: T }
  | {
      readonly ok: false;
      readonly code: 'forbidden' | 'not_found' | 'permission_denied';
      readonly events: readonly [];
    };

/**
 * Projects raw/semi-structured session events through strict redaction:
 * strips `rawInput`/`rawOutput`/`headers`/`authorization`/`_meta`/`env`,
 * scrubs all text fields, groups by turn & step, and calculates per-turn statistics.
 */
export function buildSessionInspection(
  sessionId: string,
  rawEvents: readonly RawSessionEvent[],
  extraPatterns: readonly RegExp[] = []
): SessionInspection {
  let totalRedactions = 0;
  const rows: InspectorEventRow[] = [];

  const turnStatAcc = new Map<
    number,
    {
      steps: Set<number>;
      eventCount: number;
      toolCalls: number;
      errors: number;
      inputTokens: number;
      outputTokens: number;
      cachedTokens: number;
      firstTokenMs: number | null;
      modelTimeMs: number;
      toolTimeMs: number;
    }
  >();

  for (const raw of rawEvents) {
    // Strip forbidden structural members first (counts stripped fields too).
    const sanitized = sanitizePayload(raw, extraPatterns);
    totalRedactions += sanitized.redactions;

    const cleanSummary = redactString(raw.summary ?? '', extraPatterns);
    const cleanError = raw.error
      ? redactString(raw.error, extraPatterns)
      : null;
    const cleanTool = raw.toolName
      ? redactString(raw.toolName, extraPatterns).text
      : null;

    const status = raw.status ?? (cleanError ? 'failed' : 'ok');
    const row: InspectorEventRow = {
      eventId: raw.eventId,
      turn: raw.turn,
      step: raw.step,
      type: raw.type,
      at: raw.at,
      toolName: cleanTool,
      status,
      summary: cleanSummary.text,
      error: cleanError ? cleanError.text : null,
      durationMs: Math.max(0, raw.durationMs ?? 0),
      redactionCount: sanitized.redactions,
    };
    rows.push(row);

    let acc = turnStatAcc.get(raw.turn);
    if (!acc) {
      acc = {
        steps: new Set<number>(),
        eventCount: 0,
        toolCalls: 0,
        errors: 0,
        inputTokens: 0,
        outputTokens: 0,
        cachedTokens: 0,
        firstTokenMs: null,
        modelTimeMs: 0,
        toolTimeMs: 0,
      };
      turnStatAcc.set(raw.turn, acc);
    }
    acc.steps.add(raw.step);
    acc.eventCount += 1;
    if (raw.type.toLowerCase().includes('tool')) acc.toolCalls += 1;
    if (status === 'failed' || cleanError !== null) acc.errors += 1;
    acc.inputTokens += Math.max(0, raw.inputTokens ?? 0);
    acc.outputTokens += Math.max(0, raw.outputTokens ?? 0);
    acc.cachedTokens += Math.max(0, raw.cachedTokens ?? 0);
    if (raw.firstTokenMs !== undefined && acc.firstTokenMs === null) {
      acc.firstTokenMs = Math.max(0, raw.firstTokenMs);
    }
    acc.modelTimeMs += Math.max(0, raw.modelTimeMs ?? 0);
    acc.toolTimeMs += Math.max(
      0,
      raw.toolTimeMs ??
        (raw.type.toLowerCase().includes('tool') ? (raw.durationMs ?? 0) : 0)
    );
  }

  // Group events by turn -> step in deterministic ascending order.
  const turnMap = new Map<number, Map<number, InspectorEventRow[]>>();
  for (const row of rows) {
    let steps = turnMap.get(row.turn);
    if (!steps) {
      steps = new Map<number, InspectorEventRow[]>();
      turnMap.set(row.turn, steps);
    }
    const list = steps.get(row.step) ?? [];
    list.push(row);
    steps.set(row.step, list);
  }

  const turns: TurnGroup[] = [...turnMap.entries()]
    .sort(([a], [b]) => a - b)
    .map(([turn, stepsMap]) => {
      const steps: StepGroup[] = [...stepsMap.entries()]
        .sort(([a], [b]) => a - b)
        .map(([step, events]) => ({
          step,
          events,
          hasError: events.some(
            (e) => e.status === 'failed' || e.error !== null
          ),
        }));
      return {
        turn,
        steps,
        eventCount: steps.reduce((sum, s) => sum + s.events.length, 0),
        errorCount: steps.reduce(
          (sum, s) =>
            sum +
            s.events.filter((e) => e.status === 'failed' || e.error !== null)
              .length,
          0
        ),
      };
    });

  const turnStats: TurnStatisticsRow[] = [...turnStatAcc.entries()]
    .sort(([a], [b]) => a - b)
    .map(([turn, acc]) => ({
      turn,
      stepCount: acc.steps.size,
      eventCount: acc.eventCount,
      toolCalls: acc.toolCalls,
      errors: acc.errors,
      inputTokens: acc.inputTokens,
      outputTokens: acc.outputTokens,
      cachedTokens: acc.cachedTokens,
      cacheHitRatio:
        acc.inputTokens > 0
          ? Math.min(1, acc.cachedTokens / acc.inputTokens)
          : 0,
      firstTokenMs: acc.firstTokenMs,
      modelTimeMs: acc.modelTimeMs,
      toolTimeMs: acc.toolTimeMs,
    }));

  const statistics: SessionStatistics = {
    turns: turnStats,
    totalEvents: rows.length,
    totalErrors: turnStats.reduce((s, r) => s + r.errors, 0),
    totalInputTokens: turnStats.reduce((s, r) => s + r.inputTokens, 0),
    totalOutputTokens: turnStats.reduce((s, r) => s + r.outputTokens, 0),
    totalModelTimeMs: turnStats.reduce((s, r) => s + r.modelTimeMs, 0),
    totalToolTimeMs: turnStats.reduce((s, r) => s + r.toolTimeMs, 0),
  };

  return {
    sessionId,
    events: rows,
    turns,
    statistics,
    totalRedactions,
  };
}

export interface EventFilterOptions {
  readonly query?: string;
  readonly status?: 'all' | 'ok' | 'running' | 'failed' | 'cancelled';
}

/** Case-insensitive filter by event type, status, failures-only, and redacted text search. */
export function filterEvents(
  events: readonly InspectorEventRow[],
  typeFilter: string,
  failuresOnly = false,
  options: EventFilterOptions = {}
): InspectorEventRow[] {
  const needle = typeFilter.trim().toLowerCase();
  const query = (options.query ?? '').trim().toLowerCase();
  const statusFilter = options.status ?? 'all';
  return events.filter((ev) => {
    if (failuresOnly && ev.status !== 'failed' && ev.error === null)
      return false;
    if (statusFilter !== 'all' && ev.status !== statusFilter) return false;
    if (needle.length > 0 && !ev.type.toLowerCase().includes(needle))
      return false;
    if (query.length > 0) {
      const hay =
        `${ev.eventId} ${ev.type} ${ev.toolName ?? ''} ${ev.summary} ${ev.error ?? ''}`.toLowerCase();
      if (!hay.includes(query)) return false;
    }
    return true;
  });
}

/** Locates the first failed event (optionally matching a type filter) with its turn/step ancestry. */
export function locateFailure(
  events: readonly InspectorEventRow[],
  typeFilter = ''
): FailureLocation | null {
  const candidates = filterEvents(events, typeFilter, true);
  const first = candidates[0];
  if (!first) return null;
  return {
    event: first,
    turn: first.turn,
    step: first.step,
    error: first.error ?? first.summary,
  };
}

/**
 * Enforces host `entity_access` via `host.data.sessions.get(sessionId)` BEFORE
 * loading any events. A foreign or inaccessible session always returns an
 * access error and zero events.
 */
export async function loadAccessibleInspection(
  host: Host,
  sessionId: string,
  fetchEvents: (sessionId: string) => Promise<readonly RawSessionEvent[]>,
  extraPatterns: readonly RegExp[] = []
): Promise<AccessResult<SessionInspection>> {
  if (!host.permissions.has('sessions.read')) {
    return { ok: false, code: 'permission_denied', events: [] };
  }
  try {
    await host.data.sessions.get(sessionId);
  } catch (err) {
    const code =
      typeof err === 'object' && err !== null && 'code' in err
        ? (err as { code?: string }).code
        : undefined;
    if (code === 'permission_denied') {
      return { ok: false, code: 'permission_denied', events: [] };
    }
    if (code === 'not_found') {
      return { ok: false, code: 'not_found', events: [] };
    }
    return { ok: false, code: 'forbidden', events: [] };
  }
  const raw = await fetchEvents(sessionId);
  return {
    ok: true,
    data: buildSessionInspection(sessionId, raw, extraPatterns),
  };
}

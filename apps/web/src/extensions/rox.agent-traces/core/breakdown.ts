// Phase breakdown & slowest call detection for `rox.agent-traces`.
//
// Ported from charpeni/bb-plugins `plugins/agent-traces/breakdown.ts` at commit
// 3857b64acb859ac7d4d3273a753af83d731ba1ce (MIT, Copyright (c) 2026 Nicolas Charpentier).
// Changes for Rox:
// - Added `findSlowestCall` helper to pick the longest non-waiting tool call.
// - Removed hardcoded English label tables in favor of i18n keys (`phase_<name>`).

import type { Activity, Span, SpanKind, Turn } from './trace';

/** Most to least specific: when two overlap, the earlier one names the moment. */
export const PHASES = [
  'waiting',
  'startup',
  'compaction',
  'tools',
  'subagents',
  'writing',
  'thinking',
  'model',
] as const;

export type Phase = (typeof PHASES)[number];
export type PhaseTotals = Record<Phase, number>;

const SPAN_PHASES: Partial<Record<SpanKind, Phase>> = {
  waiting: 'waiting',
  startup: 'startup',
  compaction: 'compaction',
  subagent: 'subagents',
  command: 'tools',
  tool: 'tools',
  read: 'tools',
  edit: 'tools',
  search: 'tools',
  web: 'tools',
};

export interface Segment {
  phase: Phase;
  start: number;
  end: number;
}

export type TimedTurn = Pick<
  Turn,
  'start' | 'end' | 'status' | 'spans' | 'activity'
>;

export function emptyTotals(): PhaseTotals {
  return Object.fromEntries(PHASES.map((phase) => [phase, 0])) as PhaseTotals;
}

/**
 * One agent's time, split into phases using a sweep-line union of intervals so
 * overlapping tool calls are never double-counted.
 */
export function laneBreakdown(
  turn: TimedTurn,
  lane: string | null,
  now: number
): { segments: Segment[]; totals: PhaseTotals } {
  const totals = emptyTotals();
  const owner =
    lane === null ? turn : turn.spans.find((span) => span.id === lane);
  if (!owner) return { segments: [], totals };
  const from = owner.start;
  const to = owner.end ?? Math.max(now, owner.start);
  if (to <= from) return { segments: [], totals };

  const intervals: Array<{ rank: number; start: number; end: number }> = [];
  const add = (phase: Phase, start: number, end: number | null) => {
    const clippedStart = Math.max(start, from);
    const clippedEnd = Math.min(end ?? to, to);
    if (clippedEnd > clippedStart) {
      intervals.push({
        rank: PHASES.indexOf(phase),
        start: clippedStart,
        end: clippedEnd,
      });
    }
  };
  for (const span of turn.spans) {
    const phase = SPAN_PHASES[span.kind];
    if (span.parentId === lane && !span.background && phase)
      add(phase, span.start, span.end);
  }
  for (const activity of turn.activity as Activity[]) {
    if (activity.lane === lane)
      add(activity.kind, activity.start, activity.end);
  }

  const edges = intervals.flatMap(({ rank, start, end }) => [
    { at: start, rank, delta: 1 },
    { at: end, rank, delta: -1 },
  ]);
  edges.sort((a, b) => a.at - b.at);
  const counts = Array.from({ length: PHASES.length }, () => 0);
  const modelRank = PHASES.indexOf('model');
  const segments: Segment[] = [];
  let cursor = from;
  let index = 0;

  const emit = (until: number) => {
    if (until <= cursor) return;
    const rank = counts.findIndex((count) => count > 0);
    const phase = PHASES[rank === -1 ? modelRank : rank]!;
    const last = segments[segments.length - 1];
    if (last && last.phase === phase && last.end === cursor) last.end = until;
    else segments.push({ phase, start: cursor, end: until });
    totals[phase] += until - cursor;
    cursor = until;
  };

  while (index < edges.length) {
    const at = edges[index]!.at;
    emit(at);
    while (index < edges.length && edges[index]!.at === at) {
      const edge = edges[index]!;
      counts[edge.rank] = (counts[edge.rank] ?? 0) + edge.delta;
      index++;
    }
  }
  emit(to);
  return { segments, totals };
}

export interface TurnStats {
  readonly durationMs: number;
  readonly phases: PhaseTotals;
  readonly modelMs: number;
  readonly toolCalls: number;
  readonly subagents: number;
  readonly childSessions: number;
  readonly errors: number;
  readonly subagentTokens: number | null;
}

const NOT_TOOL_CALLS = new Set<SpanKind>([
  'subagent',
  'thread',
  'waiting',
  'startup',
  'compaction',
  'error',
]);

export function isToolCall(span: Pick<Span, 'kind'>): boolean {
  return !NOT_TOOL_CALLS.has(span.kind);
}

export function waitsOnUser(
  span: Span,
  spans: readonly Span[],
  now: number
): boolean {
  if (span.kind === 'waiting') return true;
  const end = span.end ?? now;
  const duration = end - span.start;
  if (duration <= 0) return false;
  let waited = 0;
  for (const wait of spans) {
    if (wait.kind !== 'waiting') continue;
    waited += Math.max(
      0,
      Math.min(end, wait.end ?? now) - Math.max(span.start, wait.start)
    );
  }
  return waited >= duration / 2;
}

export function turnStats(turn: TimedTurn, now: number): TurnStats {
  const end = turn.end ?? Math.max(now, turn.start);
  let toolCalls = 0;
  let subagents = 0;
  let childSessions = 0;
  let errors = turn.status === 'failed' ? 1 : 0;
  let subagentTokens: number | null = null;

  for (const span of turn.spans) {
    if (span.kind === 'thread') {
      if (span.parentId === null) childSessions++;
      continue;
    }
    if (span.parentId?.startsWith('thread:')) continue;
    if (span.kind === 'subagent') {
      subagents++;
      if (span.tokens !== null)
        subagentTokens = (subagentTokens ?? 0) + span.tokens;
    }
    if (isToolCall(span)) toolCalls++;
    if (span.status === 'failed') errors++;
  }

  const { totals } = laneBreakdown(turn, null, now);
  return {
    durationMs: end - turn.start,
    phases: totals,
    modelMs: totals.thinking + totals.writing + totals.model,
    toolCalls,
    subagents,
    childSessions,
    errors,
    subagentTokens,
  };
}

/** Finds the longest non-waiting tool call span in a turn (for overlapping call analysis). */
export function findSlowestCall(
  turn: TimedTurn,
  now: number
): { span: Span; durationMs: number } | null {
  let best: { span: Span; durationMs: number } | null = null;
  for (const span of turn.spans) {
    if (!isToolCall(span) || waitsOnUser(span, turn.spans, now)) continue;
    const durationMs = Math.max(0, (span.end ?? now) - span.start);
    if (!best || durationMs > best.durationMs) {
      best = { span, durationMs };
    }
  }
  return best;
}

// Timeline span builder over Rox journal projection frames for `rox.agent-traces`.
//
// Rewritten for Rox over Contract v0.1 §19 `ProjectedEntry` frames while
// keeping compatible `Turn`, `Span`, and `Activity` shapes for the ported
// breakdown, insights, and export modules.

import { scrubText } from './redact';

export type SpanKind =
  | 'command'
  | 'tool'
  | 'read'
  | 'edit'
  | 'search'
  | 'web'
  | 'subagent'
  | 'thread'
  | 'waiting'
  | 'startup'
  | 'compaction'
  | 'background'
  | 'error';

export type SpanStatus = 'running' | 'completed' | 'failed' | 'cancelled';

export interface Span {
  readonly id: string;
  readonly parentId: string | null;
  readonly kind: SpanKind;
  readonly name: string;
  readonly detail: string;
  readonly start: number;
  readonly end: number | null;
  readonly status: SpanStatus;
  readonly background: boolean;
  readonly exitCode: number | null;
  readonly error: string | null;
  readonly tokens: number | null;
  readonly launchedBy?: string | null;
}

export interface Activity {
  readonly lane: string | null;
  readonly kind: 'thinking' | 'writing';
  readonly start: number;
  readonly end: number | null;
}

export interface Turn {
  readonly id: string;
  readonly index: number;
  readonly start: number;
  readonly end: number | null;
  readonly status: SpanStatus;
  readonly prompt: string;
  readonly sender: string;
  readonly spans: Span[];
  readonly activity: Activity[];
  readonly timingUnavailable?: boolean;
}

export interface SessionInfo {
  readonly id: string;
  readonly title: string;
  readonly projectId: string | null;
  readonly providerId: string | null;
  readonly parentSessionId: string | null;
}

/** One entry from Rox's redacting journal projection (Contract §19). */
export interface JournalFrame {
  readonly entryId: string;
  readonly at: string;
  readonly turn: number;
  readonly kind:
    | 'user_prompt'
    | 'agent_message'
    | 'agent_thought'
    | 'tool_call'
    | 'tool_result'
    | 'permission'
    | 'elicitation'
    | 'subagent_start'
    | 'subagent_end'
    | 'lifecycle';
  readonly toolCallId?: string;
  readonly parentToolCallId?: string | null;
  readonly toolName?: string;
  readonly toolKind?: SpanKind;
  readonly status?: SpanStatus;
  readonly text?: string;
  readonly exitCode?: number;
  readonly error?: string;
  readonly tokens?: number;
  readonly background?: boolean;
  readonly replayed?: boolean;
}

export function basename(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] ?? path;
}

export function commandWords(command: string): string[] {
  const words: string[] = [];
  let current = '';
  let quote: '"' | "'" | null = null;
  for (let i = 0; i < command.length; i++) {
    const ch = command[i]!;
    if (quote) {
      if (ch === quote) quote = null;
      else current += ch;
    } else if (ch === '"' || ch === "'") {
      quote = ch;
    } else if (/\s/.test(ch)) {
      if (current) {
        words.push(current);
        current = '';
      }
    } else {
      current += ch;
    }
  }
  if (current) words.push(current);
  return words;
}

export function formatDuration(ms: number): string {
  const safe = Math.max(0, Math.round(ms));
  if (safe < 1000) return `${safe}ms`;
  const seconds = safe / 1000;
  if (seconds < 60)
    return `${seconds % 1 === 0 ? seconds.toFixed(0) : seconds.toFixed(1)}s`;
  const mins = Math.floor(seconds / 60);
  const rem = Math.round(seconds % 60);
  return `${mins}m ${rem}s`;
}

export function formatTokens(tokens: number): string {
  if (tokens >= 1000) return `${(tokens / 1000).toFixed(1)}k`;
  return String(Math.round(tokens));
}

function classifyToolKind(name: string, declared?: SpanKind): SpanKind {
  if (declared) return declared;
  const lower = name.toLowerCase();
  if (
    lower.includes('shell') ||
    lower.includes('terminal') ||
    lower.includes('bash') ||
    lower.includes('command')
  ) {
    return 'command';
  }
  if (lower.includes('read')) return 'read';
  if (lower.includes('edit') || lower.includes('write')) return 'edit';
  if (
    lower.includes('search') ||
    lower.includes('grep') ||
    lower.includes('rg')
  )
    return 'search';
  if (lower.includes('web') || lower.includes('fetch')) return 'web';
  if (lower.includes('subagent') || lower.includes('agent')) return 'subagent';
  return 'tool';
}

/**
 * Builds scrubbed `Turn[]` timelines from Rox journal frames.
 * Every text field is scrubbed through `scrubText` so no secret enters UI or exports.
 */
export function buildTurnsFromFrames(
  frames: readonly JournalFrame[],
  extraPatterns: readonly RegExp[] = []
): Turn[] {
  const sorted = [...frames].sort(
    (a, b) => Date.parse(a.at) - Date.parse(b.at)
  );
  const byTurn = new Map<
    number,
    {
      start: number;
      end: number | null;
      prompt: string;
      status: SpanStatus;
      spans: Map<string, Span>;
      activity: Activity[];
      replayedCount: number;
      totalCount: number;
    }
  >();

  const ensureTurn = (turnIdx: number, atMs: number) => {
    let bucket = byTurn.get(turnIdx);
    if (!bucket) {
      bucket = {
        start: atMs,
        end: null,
        prompt: '',
        status: 'running',
        spans: new Map(),
        activity: [],
        replayedCount: 0,
        totalCount: 0,
      };
      byTurn.set(turnIdx, bucket);
    }
    if (atMs < bucket.start) bucket.start = atMs;
    return bucket;
  };

  for (const frame of sorted) {
    const atMs = Date.parse(frame.at);
    if (Number.isNaN(atMs)) continue;
    const bucket = ensureTurn(frame.turn, atMs);
    bucket.totalCount += 1;
    if (frame.replayed) bucket.replayedCount += 1;

    const cleanText = frame.text
      ? scrubText(frame.text, extraPatterns).text
      : '';
    const cleanError = frame.error
      ? scrubText(frame.error, extraPatterns).text
      : null;

    switch (frame.kind) {
      case 'user_prompt': {
        if (!bucket.prompt) bucket.prompt = cleanText;
        break;
      }
      case 'agent_thought': {
        bucket.activity.push({
          lane: frame.parentToolCallId ?? null,
          kind: 'thinking',
          start: atMs,
          end: atMs,
        });
        break;
      }
      case 'agent_message': {
        bucket.activity.push({
          lane: frame.parentToolCallId ?? null,
          kind: 'writing',
          start: atMs,
          end: atMs,
        });
        bucket.end = Math.max(bucket.end ?? atMs, atMs);
        break;
      }
      case 'tool_call': {
        const id = frame.toolCallId ?? frame.entryId;
        const name = scrubText(frame.toolName ?? 'tool', extraPatterns).text;
        const kind = classifyToolKind(name, frame.toolKind);
        bucket.spans.set(id, {
          id,
          parentId: frame.parentToolCallId ?? null,
          kind,
          name,
          detail: cleanText,
          start: atMs,
          end: null,
          status: frame.status ?? 'running',
          background: Boolean(frame.background),
          exitCode: frame.exitCode ?? null,
          error: cleanError,
          tokens: frame.tokens ?? null,
        });
        break;
      }
      case 'tool_result': {
        const id = frame.toolCallId ?? frame.entryId;
        const existing = bucket.spans.get(id);
        const status: SpanStatus =
          frame.status ?? (cleanError ? 'failed' : 'completed');
        if (existing) {
          bucket.spans.set(id, {
            ...existing,
            end: Math.max(existing.start, atMs),
            status,
            exitCode: frame.exitCode ?? existing.exitCode,
            error: cleanError ?? existing.error,
            detail: existing.detail || cleanText,
            tokens: frame.tokens ?? existing.tokens,
          });
        } else {
          const name = scrubText(frame.toolName ?? 'tool', extraPatterns).text;
          bucket.spans.set(id, {
            id,
            parentId: frame.parentToolCallId ?? null,
            kind: classifyToolKind(name, frame.toolKind),
            name,
            detail: cleanText,
            start: atMs,
            end: atMs,
            status,
            background: Boolean(frame.background),
            exitCode: frame.exitCode ?? null,
            error: cleanError,
            tokens: frame.tokens ?? null,
          });
        }
        bucket.end = Math.max(bucket.end ?? atMs, atMs);
        break;
      }
      case 'subagent_start': {
        const id = frame.toolCallId ?? frame.entryId;
        bucket.spans.set(id, {
          id,
          parentId: frame.parentToolCallId ?? null,
          kind: 'subagent',
          name: scrubText(frame.toolName ?? 'subagent', extraPatterns).text,
          detail: cleanText,
          start: atMs,
          end: null,
          status: 'running',
          background: Boolean(frame.background),
          exitCode: null,
          error: null,
          tokens: frame.tokens ?? null,
        });
        break;
      }
      case 'subagent_end': {
        const id = frame.toolCallId ?? frame.entryId;
        const existing = bucket.spans.get(id);
        const status: SpanStatus =
          frame.status ?? (cleanError ? 'failed' : 'completed');
        if (existing) {
          bucket.spans.set(id, {
            ...existing,
            end: Math.max(existing.start, atMs),
            status,
            error: cleanError ?? existing.error,
            tokens: frame.tokens ?? existing.tokens,
          });
        }
        bucket.end = Math.max(bucket.end ?? atMs, atMs);
        break;
      }
      case 'permission':
      case 'elicitation': {
        const id = frame.toolCallId ?? frame.entryId;
        const existing = bucket.spans.get(id);
        if (!existing) {
          bucket.spans.set(id, {
            id,
            parentId: frame.parentToolCallId ?? null,
            kind: 'waiting',
            name: frame.toolName ?? frame.kind,
            detail: cleanText,
            start: atMs,
            end:
              frame.status === 'completed' || frame.status === 'failed'
                ? atMs
                : null,
            status: frame.status ?? 'running',
            background: false,
            exitCode: null,
            error: cleanError,
            tokens: null,
          });
        } else {
          bucket.spans.set(id, {
            ...existing,
            end: Math.max(existing.start, atMs),
            status: frame.status ?? 'completed',
          });
        }
        break;
      }
      case 'lifecycle': {
        if (
          frame.status === 'completed' ||
          frame.status === 'failed' ||
          frame.status === 'cancelled'
        ) {
          bucket.status = frame.status;
          bucket.end = Math.max(bucket.end ?? atMs, atMs);
        }
        break;
      }
    }
  }

  return [...byTurn.entries()]
    .sort(([a], [b]) => a - b)
    .map(([turnIndex, bucket]) => {
      const spans = [...bucket.spans.values()].sort(
        (a, b) => a.start - b.start || a.id.localeCompare(b.id)
      );
      let maxEnd = bucket.end ?? bucket.start;
      for (const s of spans) {
        if (s.end !== null && s.end > maxEnd) maxEnd = s.end;
      }
      const allCompleted =
        spans.length > 0 && spans.every((s) => s.end !== null);
      const turnEnd = bucket.end ?? (allCompleted ? maxEnd : null);
      const status: SpanStatus =
        bucket.status !== 'running'
          ? bucket.status
          : spans.some((s) => s.status === 'failed')
            ? 'failed'
            : allCompleted
              ? 'completed'
              : 'running';

      return {
        id: `turn-${turnIndex}`,
        index: turnIndex,
        start: bucket.start,
        end: turnEnd,
        status,
        prompt: bucket.prompt,
        sender: 'user',
        spans,
        activity: bucket.activity,
        timingUnavailable:
          bucket.totalCount > 0 && bucket.replayedCount === bucket.totalCount,
      };
    });
}

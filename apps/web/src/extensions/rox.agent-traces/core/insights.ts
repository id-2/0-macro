// Command grouping, session totals, and turn comparison for `rox.agent-traces`.
//
// Ported from charpeni/bb-plugins `plugins/agent-traces/insights.ts` at commit
// 3857b64acb859ac7d4d3273a753af83d731ba1ce (MIT, Copyright (c) 2026 Nicolas Charpentier).
// Changes for Rox: renamed `threadId` fields to `sessionId`.

import {
  emptyTotals,
  isToolCall,
  PHASES,
  type Phase,
  type PhaseTotals,
  type TurnStats,
  turnStats,
} from './breakdown';
import { basename, commandWords, type Span, type Turn } from './trace';

const SUBCOMMAND_PROGRAMS = new Set([
  'git',
  'gh',
  'npm',
  'pnpm',
  'yarn',
  'bun',
  'npx',
  'bunx',
  'docker',
  'kubectl',
  'cargo',
  'go',
  'make',
  'uv',
  'pip',
  'pip3',
  'brew',
  'terraform',
  'aws',
  'gcloud',
]);

const SCRIPT_RUNNERS = new Set([
  'node',
  'python',
  'python3',
  'ruby',
  'bash',
  'sh',
  'zsh',
  'deno',
  'tsx',
]);

const WRAPPERS = new Set([
  'timeout',
  'time',
  'nice',
  'env',
  'sudo',
  'nohup',
  'stdbuf',
  'exec',
  'command',
]);

const SHELLS = new Set(['bash', 'sh', 'zsh']);
const RUN_SUBCOMMANDS = new Set(['run', 'exec', 'x', 'dlx']);
const TWO_LEVEL_PROGRAMS = new Set(['gh', 'gcloud', 'aws', 'az']);
const VALUED_OPTIONS: Record<string, Set<string>> = {
  git: new Set(['-C', '-c', '--git-dir', '--work-tree']),
  pnpm: new Set(['-C', '--dir', '--filter', '-F']),
  npm: new Set(['--prefix', '-w', '--workspace']),
  docker: new Set(['-H', '--context']),
  kubectl: new Set(['-n', '--namespace', '--context']),
  make: new Set(['-C', '-f']),
  go: new Set(['-C']),
};

const REDIRECTION = /^(\d*[<>]|&>)/;

function signatureOfWords(words: string[], depth = 0): string {
  let rest = words.filter((word) => !REDIRECTION.test(word));
  while (rest.length > 0 && WRAPPERS.has(basename(rest[0]!))) {
    rest = rest.slice(1);
    while (
      rest.length > 0 &&
      (rest[0]!.startsWith('-') || /^[\d.]+[smhd]?$/.test(rest[0]!))
    ) {
      rest = rest.slice(1);
    }
  }
  const program = rest[0] ? basename(rest[0]) : '';
  if (!program) return 'shell';
  const args = rest.slice(1);
  if (SUBCOMMAND_PROGRAMS.has(program)) {
    const valued = VALUED_OPTIONS[program] ?? new Set<string>();
    const bare = args.filter(
      (word, index) =>
        !word.startsWith('-') && !valued.has(args[index - 1] ?? '')
    );
    const [sub, next] = bare;
    if (!sub) return program;
    const twoLevels =
      RUN_SUBCOMMANDS.has(sub) || TWO_LEVEL_PROGRAMS.has(program);
    return twoLevels && next
      ? `${program} ${sub} ${next}`
      : `${program} ${sub}`;
  }
  const inline = args.findIndex((word) => /^-[a-z]*c$/.test(word));
  if (SHELLS.has(program) && inline !== -1 && args[inline + 1] && depth < 2) {
    return signatureOfWords(commandWords(args[inline + 1]!), depth + 1);
  }
  if (SCRIPT_RUNNERS.has(program)) {
    const moduleIndex = args.indexOf('-m');
    if (moduleIndex !== -1 && args[moduleIndex + 1]) {
      return `${program} -m ${args[moduleIndex + 1]}`;
    }
    if (
      args.some((word) => word === '-e' || word === '-c' || word === '--eval')
    ) {
      return `${program} -e`;
    }
    const script = args.find((word) => !word.startsWith('-'));
    return script ? `${program} ${basename(script)}` : `${program} (inline)`;
  }
  return program;
}

export function signatureOf(
  span: Span,
  byId: ReadonlyMap<string, Span>
): string | null {
  if (!isToolCall(span)) return null;
  switch (span.kind) {
    case 'command': {
      const words = commandWords(span.detail);
      return words.length > 0 || !span.name || span.name === 'shell'
        ? signatureOfWords(words)
        : span.name;
    }
    case 'background': {
      const launcher = span.launchedBy ? byId.get(span.launchedBy) : undefined;
      const source = launcher ? signatureOf(launcher, byId) : null;
      return source ? `${source} (background)` : 'background task';
    }
    case 'tool':
    case 'web':
      return span.name;
    default:
      return span.name || span.kind;
  }
}

export interface CommandStat {
  readonly signature: string;
  readonly count: number;
  readonly totalMs: number;
  readonly avgMs: number;
  readonly maxMs: number;
  readonly failures: number;
  readonly sessions: number;
  readonly slowest: {
    readonly sessionId: string;
    readonly turnId: string;
    readonly turnIndex: number;
    readonly spanId: string;
    readonly durationMs: number;
  };
}

interface Accumulator {
  signature: string;
  count: number;
  totalMs: number;
  maxMs: number;
  failures: number;
  sessionIds: Set<string>;
  slowest: CommandStat['slowest'];
}

export function commandStats(
  sessions: ReadonlyArray<{ sessionId: string; turns: readonly Turn[] }>,
  now: number,
  limit = 50
): CommandStat[] {
  const rows = new Map<string, Accumulator>();
  for (const { sessionId, turns } of sessions) {
    for (const turn of turns) {
      const byId = new Map(turn.spans.map((span) => [span.id, span]));
      for (const span of turn.spans) {
        if (span.parentId?.startsWith('thread:')) continue;
        const signature = signatureOf(span, byId);
        if (!signature) continue;
        const durationMs = Math.max(0, (span.end ?? now) - span.start);
        const row = rows.get(signature) ?? {
          signature,
          count: 0,
          totalMs: 0,
          maxMs: -1,
          failures: 0,
          sessionIds: new Set<string>(),
          slowest: {
            sessionId,
            turnId: turn.id,
            turnIndex: turn.index,
            spanId: span.id,
            durationMs,
          },
        };
        row.count++;
        row.totalMs += durationMs;
        if (span.status === 'failed') row.failures++;
        row.sessionIds.add(sessionId);
        if (durationMs > row.maxMs) {
          row.maxMs = durationMs;
          row.slowest = {
            sessionId,
            turnId: turn.id,
            turnIndex: turn.index,
            spanId: span.id,
            durationMs,
          };
        }
        rows.set(signature, row);
      }
    }
  }
  return [...rows.values()]
    .map(({ sessionIds, ...row }) => ({
      ...row,
      maxMs: Math.max(0, row.maxMs),
      avgMs: row.count > 0 ? row.totalMs / row.count : 0,
      sessions: sessionIds.size,
    }))
    .sort((a, b) => b.totalMs - a.totalMs || b.count - a.count)
    .slice(0, limit);
}

export interface SessionTotals {
  readonly turns: number;
  readonly activeMs: number;
  readonly phases: PhaseTotals;
  readonly toolCalls: number;
  readonly subagents: number;
  readonly errors: number;
  readonly longestTurnMs: number;
  readonly runningSince: number | null;
  readonly lastTurnAt: number | null;
}

export function sessionTotals(
  turns: readonly Turn[],
  now: number
): SessionTotals {
  let activeMs = 0;
  const phases = emptyTotals();
  let toolCalls = 0;
  let subagents = 0;
  let errors = 0;
  let longestTurnMs = 0;
  let runningSince: number | null = null;
  for (const turn of turns) {
    const stats = turnStats(turn, now);
    activeMs += stats.durationMs;
    longestTurnMs = Math.max(longestTurnMs, stats.durationMs);
    for (const phase of PHASES) phases[phase] += stats.phases[phase];
    toolCalls += stats.toolCalls;
    subagents += stats.subagents;
    errors += stats.errors;
    if (turn.end === null) runningSince = turn.start;
  }
  return {
    turns: turns.length,
    activeMs,
    phases,
    toolCalls,
    subagents,
    errors,
    longestTurnMs,
    runningSince,
    lastTurnAt: turns[turns.length - 1]?.start ?? null,
  };
}

export interface TurnComparison {
  readonly a: TurnStats;
  readonly b: TurnStats;
  readonly phases: ReadonlyArray<{
    readonly phase: Phase;
    readonly a: number;
    readonly b: number;
  }>;
  readonly commands: ReadonlyArray<{
    readonly signature: string;
    readonly a: { readonly count: number; readonly totalMs: number };
    readonly b: { readonly count: number; readonly totalMs: number };
  }>;
}

export function compareTurns(
  a: Turn,
  b: Turn,
  now: number,
  limit = 30
): TurnComparison {
  const statsA = turnStats(a, now);
  const statsB = turnStats(b, now);
  const byA = commandStats(
    [{ sessionId: '', turns: [a] }],
    now,
    Number.POSITIVE_INFINITY
  );
  const byB = commandStats(
    [{ sessionId: '', turns: [b] }],
    now,
    Number.POSITIVE_INFINITY
  );
  const signatures = new Set([...byA, ...byB].map((row) => row.signature));
  const pick = (rows: CommandStat[], signature: string) => {
    const row = rows.find((candidate) => candidate.signature === signature);
    return { count: row?.count ?? 0, totalMs: row?.totalMs ?? 0 };
  };
  const commands = [...signatures]
    .map((signature) => ({
      signature,
      a: pick(byA, signature),
      b: pick(byB, signature),
    }))
    .sort(
      (x, y) =>
        Math.abs(y.b.totalMs - y.a.totalMs) -
          Math.abs(x.b.totalMs - x.a.totalMs) ||
        x.signature.localeCompare(y.signature)
    )
    .slice(0, limit);
  return {
    a: statsA,
    b: statsB,
    phases: PHASES.map((phase) => ({
      phase,
      a: statsA.phases[phase],
      b: statsB.phases[phase],
    })),
    commands,
  };
}

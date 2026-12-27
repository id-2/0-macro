// Data model and defaults for `rox.harness`.

export type DiagStatus = 'ok' | 'warn' | 'error';

export interface CapabilityRow {
  readonly runtimeId: string;
  readonly label: string;
  readonly tools: boolean;
  readonly streaming: boolean;
  readonly sandbox: boolean;
  readonly status: DiagStatus;
  readonly diagnostic: string;
}

export interface EvalScoreRow {
  readonly suite: string;
  readonly passed: number;
  readonly total: number;
  readonly status: DiagStatus;
}

export const DEFAULT_CAPABILITIES: readonly CapabilityRow[] = [
  {
    runtimeId: 'codex-cli',
    label: 'Codex CLI',
    tools: true,
    streaming: true,
    sandbox: true,
    status: 'ok',
    diagnostic: 'All probes passed',
  },
  {
    runtimeId: 'claude-code',
    label: 'Claude Code',
    tools: true,
    streaming: true,
    sandbox: true,
    status: 'ok',
    diagnostic: 'Ready',
  },
  {
    runtimeId: 'local-runner',
    label: 'Local runner',
    tools: true,
    streaming: false,
    sandbox: false,
    status: 'warn',
    diagnostic: 'Sandbox disabled',
  },
];

export const DEFAULT_SCORECARD: readonly EvalScoreRow[] = [
  { suite: 'tool-routing', passed: 19, total: 20, status: 'ok' },
  { suite: 'safety-bounds', passed: 15, total: 15, status: 'ok' },
  { suite: 'long-context-edit', passed: 7, total: 10, status: 'warn' },
];

export function scorePercent(row: EvalScoreRow): number {
  if (row.total <= 0) return 0;
  return Math.round((row.passed / row.total) * 100);
}
